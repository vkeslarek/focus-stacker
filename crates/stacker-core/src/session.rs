//! The one object the UI talks to: it owns the library model and the workers
//! that fill it. All state changes happen in `pump`, on the caller's thread;
//! workers only post events (see "Threading and cancellation" in design.md).

use crate::grouping::verify::SiftVerifier;
use crate::grouping::{GroupingItem, group_automatically};
use crate::image::Rgba8;
use crate::io::thumb::load_thumbnail;
use crate::jobs::{CancelToken, EventSink, Inbox, Progress};
use crate::library::{
    EditError, EditOp, GroupId, ItemId, ItemState, Library, Listing, SelectMode, scan_dir,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// Longest side of a listing thumbnail; grouping computes its descriptors from
/// the same image.
pub const THUMB_PX: u32 = 256;

/// What opening a directory did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavOutcome {
    Opened,
    /// The directory could not be read; the previous listing stays.
    Failed(String),
}

/// What Group Automatically did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupOutcome {
    Started,
    /// Groups were edited by hand; nothing changes until `confirm_regroup`.
    NeedsConfirmation,
}

enum Event {
    Thumb(ItemId, Result<Rgba8, String>),
    GroupingProgress(Progress),
    GroupingDone(Result<Vec<Vec<ItemId>>, String>),
}

/// An event tagged with the directory it belongs to; events of a directory
/// that was left are dropped.
struct Tagged {
    generation: u64,
    event: Event,
}

pub struct Session {
    library: Library,
    dir: Option<PathBuf>,
    inbox: Arc<Inbox<Tagged>>,
    rx: Receiver<Tagged>,
    generation: u64,
    /// Cancels the thumbnail and grouping workers of the current directory.
    cancel: CancelToken,
    pending_thumbs: usize,
    /// Grouping was asked for and waits for the thumbnails.
    grouping_wanted: bool,
    grouping_running: bool,
    grouping_progress: Option<f32>,
}

impl Session {
    /// `waker` is called from worker threads whenever an event is waiting for `pump`.
    pub fn new(waker: Arc<dyn Fn() + Send + Sync>) -> Session {
        let (inbox, rx) = Inbox::channel(waker);
        Session {
            library: Library::open(Listing::default()),
            dir: None,
            inbox: Arc::new(inbox),
            rx,
            generation: 0,
            cancel: CancelToken::new(),
            pending_thumbs: 0,
            grouping_wanted: false,
            grouping_running: false,
            grouping_progress: None,
        }
    }

    /// Drains the worker events into the models; true when something changed.
    pub fn pump(&mut self) -> bool {
        let mut changed = false;
        while let Ok(Tagged { generation, event }) = self.rx.try_recv() {
            if generation != self.generation {
                continue;
            }
            changed = true;
            match event {
                Event::Thumb(id, thumb) => {
                    self.library.set_thumb(id, thumb);
                    self.pending_thumbs = self.pending_thumbs.saturating_sub(1);
                    self.start_grouping_when_ready();
                }
                Event::GroupingProgress(p) => {
                    self.grouping_progress = Some(p.fraction());
                }
                Event::GroupingDone(result) => {
                    self.grouping_running = false;
                    // A failed or cancelled run leaves the groups as they are.
                    if let Ok(groups) = result {
                        self.library.replace_groups(groups);
                        self.grouping_progress = Some(1.0);
                    }
                }
            }
        }
        changed
    }

    /// Lists `dir`, discards the previous listing, its groups and its workers,
    /// and starts the thumbnails. Paths are not canonicalised.
    pub fn open_dir(&mut self, dir: &Path) -> NavOutcome {
        let listing = match scan_dir(dir) {
            Ok(l) => l,
            Err(e) => return NavOutcome::Failed(e.to_string()),
        };
        self.cancel.cancel();
        self.cancel = CancelToken::new();
        self.generation += 1;
        self.library = Library::open(listing);
        self.dir = Some(dir.to_path_buf());
        self.grouping_wanted = false;
        self.grouping_running = false;
        self.grouping_progress = None;
        self.start_thumbnails();
        NavOutcome::Opened
    }

    pub fn current_dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn edit(&mut self, op: EditOp) -> Result<(), EditError> {
        self.library.apply(op)
    }

    pub fn select_item(&mut self, id: ItemId, mode: SelectMode) {
        self.library.select_item(id, mode);
    }

    pub fn select_group(&mut self, group: GroupId, on: bool) {
        self.library.select_group(group, on);
    }

    // SPEC_DEVIATION: T59 owns group locking while a batch runs; these two
    // pass-throughs exist so the group controls (T65) can be driven against a
    // locked group before T59 lands.
    pub fn lock_groups(&mut self, ids: &[GroupId]) {
        self.library.lock_groups(ids);
    }

    pub fn unlock_group(&mut self, id: GroupId) {
        self.library.unlock_group(id);
    }

    /// Starts automatic grouping, or asks first when the groups were edited by
    /// hand (A13). Grouping runs once every thumbnail has arrived.
    pub fn group_automatically(&mut self) -> GroupOutcome {
        if self.library.manually_edited() {
            return GroupOutcome::NeedsConfirmation;
        }
        self.confirm_regroup();
        GroupOutcome::Started
    }

    /// Starts grouping without asking; the groups are replaced when it ends.
    pub fn confirm_regroup(&mut self) {
        if self.grouping_wanted || self.grouping_running {
            return;
        }
        self.grouping_wanted = true;
        self.grouping_progress = Some(0.0);
        self.start_grouping_when_ready();
    }

    /// 0.0 to 1.0 once grouping was started in this directory; 1.0 after it
    /// finished. `None` before the first run.
    pub fn grouping_progress(&self) -> Option<f32> {
        self.grouping_progress
    }

    /// True from the request until the result is installed.
    pub fn grouping_running(&self) -> bool {
        self.grouping_wanted || self.grouping_running
    }

    fn start_thumbnails(&mut self) {
        let jobs: Vec<(ItemId, PathBuf)> = self
            .library
            .items()
            .iter()
            .filter(|i| matches!(i.state, ItemState::Pending))
            .map(|i| (i.id, i.path.clone()))
            .collect();
        self.pending_thumbs = jobs.len();
        if jobs.is_empty() {
            return;
        }
        let (sink, cancel, generation) = (self.inbox.clone(), self.cancel.clone(), self.generation);
        std::thread::spawn(move || {
            jobs.par_iter().for_each(|(id, path)| {
                if cancel.is_cancelled() {
                    return;
                }
                let thumb = load_thumbnail(path, THUMB_PX).map_err(|e| e.to_string());
                sink.send(Tagged {
                    generation,
                    event: Event::Thumb(*id, thumb),
                });
            });
        });
    }

    fn start_grouping_when_ready(&mut self) {
        if !self.grouping_wanted || self.pending_thumbs > 0 {
            return;
        }
        self.grouping_wanted = false;
        self.grouping_running = true;
        let items: Vec<GroupingItem> = self
            .library
            .items()
            .iter()
            .filter_map(|i| match (&i.state, &i.meta) {
                (ItemState::Ready(thumb), Some(meta)) => Some(GroupingItem {
                    id: i.id,
                    path: i.path.clone(),
                    meta: meta.clone(),
                    thumb: thumb.clone(),
                }),
                _ => None,
            })
            .collect();
        let (sink, cancel, generation) = (self.inbox.clone(), self.cancel.clone(), self.generation);
        std::thread::spawn(move || {
            let progress = {
                let sink = sink.clone();
                move |p: Progress| {
                    sink.send(Tagged {
                        generation,
                        event: Event::GroupingProgress(p),
                    })
                }
            };
            let result = group_automatically(&items, &SiftVerifier::new(), &progress, &cancel)
                .map_err(|e| e.to_string());
            sink.send(Tagged {
                generation,
                event: Event::GroupingDone(result),
            });
        });
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
