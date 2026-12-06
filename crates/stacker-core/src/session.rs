//! The one object the UI talks to: it owns the library model and the workers
//! that fill it. All state changes happen in `pump`, on the caller's thread;
//! workers only post events (see "Threading and cancellation" in design.md).

use crate::grouping::verify::SiftVerifier;
use crate::grouping::{AutomaticGrouping, GroupingItem};
use crate::image::Rgba8;
use crate::io::source::{FileSource, FrameSource};
use crate::io::thumbnail::ThumbnailLoader;
use crate::jobs::{CancelToken, EventSink, Inbox, Progress};
use crate::library::{
    EditError, EditOperation, GroupId, ItemId, ItemState, Library, Listing, SelectMode,
};
use crate::stack::batch::{Batch, BatchEvent, GroupRunState, Records};
use crate::stack::pipeline::{GroupEvent, GroupJob, GroupPipeline, GroupRecord};
use crate::stack::settings::StackSettings;
use crate::wizard::{Wizard, WizardError, WizardGroupInput};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, PoisonError};

/// Longest side of a listing thumbnail; grouping computes its descriptors from
/// the same image.
pub const THUMBNAIL_PIXELS: u32 = 256;

/// What opening a directory did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavigationOutcome {
    /// The folder was read and is now the open one.
    Opened,
    /// The directory could not be read; the previous listing stays.
    Failed(String),
    /// A batch is running; nothing changed. Answer with `resolve_navigation`.
    ConfirmCancelBatch,
}

/// Why a wizard action was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionError {
    /// "Focus stacking" needs at least one selected group.
    NoGroupSelected,
    /// A wizard is already open.
    WizardOpen,
    /// No wizard is open.
    NoWizard,
    /// No folder is open.
    NoDirectory,
    /// The wizard cannot close while the batch runs.
    BatchRunning,
    /// Re-including and re-fusing need a group that is done and idle.
    GroupNotDone(GroupId),
    /// A re-fuse needs at least 2 frames and the group's kept alignment.
    CannotRefuse(String),
    /// The wizard refused the action.
    Wizard(WizardError),
}

impl std::fmt::Display for SessionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionError::NoGroupSelected => write!(formatter, "no group is selected"),
            SessionError::WizardOpen => write!(formatter, "the wizard is already open"),
            SessionError::NoWizard => write!(formatter, "the wizard is not open"),
            SessionError::NoDirectory => write!(formatter, "no directory is open"),
            SessionError::BatchRunning => write!(formatter, "the batch is still running"),
            SessionError::GroupNotDone(_) => write!(formatter, "the group is not done"),
            SessionError::CannotRefuse(message) => write!(formatter, "{m}", m = message),
            SessionError::Wizard(error) => write!(formatter, "{e}", e = error),
        }
    }
}

impl std::error::Error for SessionError {}

/// What Group Automatically did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupOutcome {
    /// Grouping was started.
    Started,
    /// Groups were edited by hand; nothing changes until `confirm_regroup`.
    NeedsConfirmation,
}

/// What a worker posts to the session; `pump` applies it on the caller's thread.
enum Event {
    /// The thumbnail of an item, or the message of the failure to load it.
    Thumbnail(ItemId, Result<Rgba8, String>),
    /// The progress of the grouping run with this number.
    GroupingProgress(u64, Progress),
    /// The end of the grouping run with this number: the member ids of each group, or the failure
    /// message.
    GroupingDone(u64, Result<Vec<Vec<ItemId>>, String>),
    /// An event of the batch that belongs to the wizard of this epoch.
    Batch {
        /// The wizard epoch the event was posted under; the event of a wizard that was closed is
        /// dropped.
        epoch: u64,
        /// The batch event to apply to the wizard.
        event: BatchEvent,
    },
}

/// Where the frames of a path come from.
type SourceFactory = Arc<dyn Fn(&Path) -> Arc<dyn FrameSource> + Send + Sync>;

/// An event tagged with the directory it belongs to; events of a directory
/// that was left are dropped.
struct Tagged {
    generation: u64,
    event: Event,
}

/// The object the UI talks to: it owns the library, the wizard and the workers, and applies their
/// events in `pump`.
pub struct Session {
    library: Library,
    directory: Option<PathBuf>,
    inbox: Arc<Inbox<Tagged>>,
    receiver: Receiver<Tagged>,
    generation: u64,
    /// Cancels the thumbnail and grouping workers of the current directory.
    cancel: CancelToken,
    pending_thumbnails: usize,
    /// Grouping was asked for and waits for the thumbnails.
    grouping_wanted: bool,
    grouping_running: bool,
    grouping_progress: Option<f32>,
    /// Which grouping run the events belong to; a stopped run's events are dropped.
    grouping_run: u64,
    /// Cancels the running grouping job only (the thumbnails go on).
    grouping_cancel: CancelToken,
    source_factory: SourceFactory,
    wizard: Option<Wizard>,
    /// Tells the wizard's events from those of a wizard that was closed.
    wizard_epoch: u64,
    /// What finished groups keep for a re-fuse.
    records: Records,
    /// Groups a re-fuse is running for: they are done already, so a failed or cancelled re-fuse
    /// does not check them again.
    refusing: HashSet<GroupId>,
    batch_cancel: CancelToken,
    /// The directory asked for while a batch runs.
    pending_navigation: Option<PathBuf>,
}

impl Session {
    /// `waker` is called from worker threads whenever an event is waiting for `pump`.
    pub fn new(waker: Arc<dyn Fn() + Send + Sync>) -> Session {
        let (inbox, receiver) = Inbox::channel(waker);
        Session {
            library: Library::open(Listing::default()),
            directory: None,
            inbox: Arc::new(inbox),
            receiver,
            generation: 0,
            cancel: CancelToken::new(),
            pending_thumbnails: 0,
            grouping_wanted: false,
            grouping_running: false,
            grouping_progress: None,
            grouping_run: 0,
            grouping_cancel: CancelToken::new(),
            source_factory: Arc::new(|path| Arc::new(FileSource::new(path))),
            wizard: None,
            wizard_epoch: 0,
            records: Records::default(),
            refusing: HashSet::new(),
            batch_cancel: CancelToken::new(),
            pending_navigation: None,
        }
    }

    // SPEC_DEVIATION: design.md has no way to choose where frames come from.
    // Reason: a test must observe which frames the batch decodes at full size
    // (WIZ-01 Independent Test) without touching the files.
    /// Replaces how frame files are opened for analysis and stacking; the
    /// default is `FileSource`.
    pub fn set_source_factory(&mut self, factory: SourceFactory) {
        self.source_factory = factory;
    }

    /// Drains the worker events into the models; true when something changed.
    pub fn pump(&mut self) -> bool {
        let mut changed = false;
        while let Ok(Tagged { generation, event }) = self.receiver.try_recv() {
            if generation != self.generation {
                continue;
            }
            changed = true;
            match event {
                Event::Thumbnail(id, thumbnail) => {
                    self.library.set_thumbnail(id, thumbnail);
                    self.pending_thumbnails = self.pending_thumbnails.saturating_sub(1);
                    self.start_grouping_when_ready();
                }
                Event::GroupingProgress(run, _) | Event::GroupingDone(run, _)
                    if run != self.grouping_run => {}
                Event::GroupingProgress(_, progress) => {
                    self.grouping_progress = Some(progress.fraction());
                }
                Event::GroupingDone(_, result) => {
                    self.grouping_running = false;
                    // A failed or cancelled run leaves the groups as they are.
                    if let Ok(groups) = result {
                        self.library.replace_groups(groups);
                        self.grouping_progress = Some(1.0);
                    }
                }
                Event::Batch { epoch, event } => {
                    if epoch == self.wizard_epoch
                        && let Some(wizard) = &mut self.wizard
                    {
                        // A group is editable again once it has left the batch.
                        if let BatchEvent::State { group, state } = &event
                            && state.is_final()
                        {
                            self.library.unlock_group(*group);
                            // A stacked group stays unchecked; one that failed or was
                            // cancelled is checked again so it can run again. A re-fuse that
                            // failed leaves its done group (and its output) unchecked.
                            let refused = self.refusing.remove(group);
                            if !refused
                                && matches!(
                                    state,
                                    GroupRunState::Failed { .. } | GroupRunState::Cancelled
                                )
                            {
                                self.library.select_group(*group, true);
                            }
                        }
                        wizard.apply_batch(event);
                    }
                }
            }
        }
        changed
    }

    /// Lists `directory`, discards the previous listing, its groups and its workers,
    /// and starts the thumbnails. Paths are not canonicalised. While a batch
    /// runs it changes nothing and asks first (`ConfirmCancelBatch`).
    pub fn open_directory(&mut self, directory: &Path) -> NavigationOutcome {
        if self.batch_running() {
            self.pending_navigation = Some(directory.to_path_buf());
            return NavigationOutcome::ConfirmCancelBatch;
        }
        self.navigate(directory)
    }

    // SPEC_DEVIATION: returns the outcome of the navigation instead of nothing.
    // Reason: accepting can still fail (unreadable directory) and the caller
    // must be able to show it; declining returns `None`.
    /// The answer to `ConfirmCancelBatch`: accepting cancels the batch and
    /// navigates, declining keeps the batch and the listing.
    pub fn resolve_navigation(&mut self, cancel_batch: bool) -> Option<NavigationOutcome> {
        let directory = self.pending_navigation.take()?;
        if !cancel_batch {
            return None;
        }
        self.batch_cancel.cancel();
        Some(self.navigate(&directory))
    }

    /// Reads `directory` and makes it the open folder, cancelling the old folder's workers and
    /// wizard; on a read error the old folder stays.
    fn navigate(&mut self, directory: &Path) -> NavigationOutcome {
        let listing = match Listing::scan(directory) {
            Ok(scanned) => scanned,
            Err(error) => return NavigationOutcome::Failed(error.to_string()),
        };
        self.discard_wizard();
        self.cancel.cancel();
        self.cancel = CancelToken::new();
        self.grouping_cancel.cancel();
        self.grouping_run += 1;
        self.generation += 1;
        self.library = Library::open(listing);
        self.directory = Some(directory.to_path_buf());
        self.grouping_wanted = false;
        self.grouping_running = false;
        self.grouping_progress = None;
        self.start_thumbnails();
        NavigationOutcome::Opened
    }

    /// The open folder, if any.
    pub fn current_directory(&self) -> Option<&Path> {
        self.directory.as_deref()
    }

    /// The library model the browser shows.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Applies a manual edit of the groups to the library.
    pub fn edit(&mut self, operation: EditOperation) -> Result<(), EditError> {
        self.library.apply(operation)
    }

    /// Selects items as `mode` says.
    pub fn select_item(&mut self, id: ItemId, mode: SelectMode) {
        self.library.select_item(id, mode);
    }

    /// Deselects every item.
    pub fn clear_selection(&mut self) {
        self.library.clear_item_selection();
    }

    /// Sets whether the group is selected.
    pub fn select_group(&mut self, group: GroupId, on: bool) {
        self.library.select_group(group, on);
    }

    /// Locks groups as a running batch does (the batch itself locks through
    /// the same library calls). Exposed so group controls can be exercised
    /// against a locked group without running a batch.
    pub fn lock_groups(&mut self, ids: &[GroupId]) {
        self.library.lock_groups(ids);
    }

    /// Records that a re-fuse is running for `group`, as `refuse` does.
    #[cfg(test)]
    pub(crate) fn mark_refusing(&mut self, group: GroupId) {
        self.refusing.insert(group);
    }

    /// Posts `event` as a batch worker would, for the wizard that is open now; `pump` applies it.
    #[cfg(test)]
    pub(crate) fn post_batch_event(&self, event: BatchEvent) {
        self.inbox.send(Tagged {
            generation: self.generation,
            event: Event::Batch {
                epoch: self.wizard_epoch,
                event,
            },
        });
    }

    /// Unchecks every group.
    pub fn clear_group_checks(&mut self) {
        self.library.clear_group_checks();
    }

    /// Lifts the lock of a group.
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

    /// Cancels automatic grouping, whether it waits for the thumbnails or
    /// runs; the groups stay as they were and nothing it computed is applied.
    pub fn stop_grouping(&mut self) {
        self.grouping_cancel.cancel();
        self.grouping_run += 1;
        self.grouping_wanted = false;
        self.grouping_running = false;
        self.grouping_progress = None;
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

    /// True from the start of processing until every group is final.
    pub fn batch_running(&self) -> bool {
        self.wizard
            .as_ref()
            .and_then(Wizard::batch)
            .is_some_and(|batch| !batch.finished())
    }

    /// The open wizard, if any.
    pub fn wizard(&self) -> Option<&Wizard> {
        self.wizard.as_ref()
    }

    /// The open wizard for changes, if any.
    pub fn wizard_mutable(&mut self) -> Option<&mut Wizard> {
        self.wizard.as_mut()
    }

    /// Opens the wizard for the selected groups; nothing is analysed before
    /// processing (A16).
    pub fn open_wizard(&mut self) -> Result<(), SessionError> {
        if self.wizard.is_some() {
            return Err(SessionError::WizardOpen);
        }
        if !self.library.stack_action_visible() {
            return Err(SessionError::NoGroupSelected);
        }
        let inputs: Vec<WizardGroupInput> = self
            .library
            .groups()
            .iter()
            .filter(|group| group.selected)
            .map(|group| WizardGroupInput {
                id: group.id,
                name: group.name.clone(),
                items: group.members.clone(),
            })
            .collect();
        self.wizard_epoch += 1;
        self.wizard = Some(Wizard::open(inputs));
        Ok(())
    }

    /// Starts the batch for the wizard's plan: the toggled-on frames of every
    /// group, which are locked until each group is final and whose group checks clear.
    pub fn start_processing(&mut self) -> Result<(), SessionError> {
        let directory = self.directory.clone().ok_or(SessionError::NoDirectory)?;
        let wizard = self.wizard.as_mut().ok_or(SessionError::NoWizard)?;
        let plan = wizard.start().map_err(SessionError::Wizard)?;
        let settings = *wizard.settings();
        let ids: Vec<GroupId> = plan.iter().map(|planned| planned.group).collect();
        self.library.lock_groups(&ids);
        // The batch owns these groups now: their checks clear (UI design system U13). `pump`
        // checks a group again if it fails or is cancelled, so it can run again.
        for id in &ids {
            self.library.select_group(*id, false);
        }
        let jobs: Vec<GroupJob> = plan
            .iter()
            .map(|planned| GroupJob {
                group: planned.group,
                name: planned.name.clone(),
                directory: directory.clone(),
                frames: self.sources_of(&planned.items),
            })
            .collect();
        self.batch_cancel = CancelToken::new();
        self.records = Records::default();
        self.refusing.clear();
        let (cancel, records) = (self.batch_cancel.clone(), self.records.clone());
        let (inbox, generation, epoch) = (self.inbox.clone(), self.generation, self.wizard_epoch);
        let sink = Arc::new(move |event: BatchEvent| {
            inbox.send(Tagged {
                generation,
                event: Event::Batch { epoch, event },
            })
        });
        std::thread::spawn(move || {
            Batch::new(jobs, settings, sink, cancel)
                .recording(records)
                .run()
        });
        Ok(())
    }

    /// Puts excluded frames of a done group back for the next re-fuse
    /// (Wizard AC 10); nothing runs until `refuse`. Frames that cannot be
    /// re-included (not excluded, undecodable) are skipped.
    pub fn reinclude(&mut self, group: GroupId, items: &[ItemId]) -> Result<(), SessionError> {
        let wizard = self.wizard.as_mut().ok_or(SessionError::NoWizard)?;
        if wizard.refuse_indices(group).is_none() {
            return Err(SessionError::GroupNotDone(group));
        }
        for &item in items {
            wizard.set_reinclude(group, item, true);
        }
        Ok(())
    }

    /// Fuses a done group again with the frames it now has on (the ones not
    /// excluded plus the re-included ones), from the alignment kept at
    /// processing: no alignment runs, and the group's TIFF is overwritten.
    /// The group shows as fusing until the new file is written.
    pub fn refuse(&mut self, group: GroupId) -> Result<(), SessionError> {
        let (include, settings, record) = self.refuse_inputs(group)?;
        self.batch_cancel = CancelToken::new();
        let cancel = self.batch_cancel.clone();
        let (inbox, generation, epoch) = (self.inbox.clone(), self.generation, self.wizard_epoch);
        let post = move |event: BatchEvent| {
            inbox.send(Tagged {
                generation,
                event: Event::Batch { epoch, event },
            })
        };
        self.mark_fusing(group);
        self.refusing.insert(group);
        self.library.lock_groups(&[group]);
        std::thread::spawn(move || {
            Self::fuse_again(group, &include, &settings, &record, &post, &cancel)
        });
        Ok(())
    }

    /// What a re-fuse of `group` needs: the job indices of the frames to fuse,
    /// the wizard's settings and the record the first run kept. An error when
    /// the group is not done, has fewer than 2 frames or lost its alignment.
    fn refuse_inputs(
        &self,
        group: GroupId,
    ) -> Result<(Vec<usize>, StackSettings, GroupRecord), SessionError> {
        let wizard = self.wizard.as_ref().ok_or(SessionError::NoWizard)?;
        let include = wizard
            .refuse_indices(group)
            .ok_or(SessionError::GroupNotDone(group))?;
        if include.len() < 2 {
            return Err(SessionError::CannotRefuse(
                "a stack needs at least 2 frames".into(),
            ));
        }
        let settings = *wizard.settings();
        let record = self
            .record_of(group)
            .ok_or_else(|| SessionError::CannotRefuse("the group's alignment is gone".into()))?;
        Ok((include, settings, record))
    }

    /// The record the first run kept for `group`, if any. A poisoned map is still a valid map,
    /// so the record is there after a panic elsewhere.
    fn record_of(&self, group: GroupId) -> Option<GroupRecord> {
        self.records
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&group)
            .cloned()
    }

    /// The group leaves `Done` before the worker starts, so a second click
    /// finds it busy.
    fn mark_fusing(&mut self, group: GroupId) {
        if let Some(wizard) = self.wizard.as_mut() {
            wizard.apply_batch(BatchEvent::State {
                group,
                state: GroupRunState::Fusing,
            });
            wizard.apply_batch(BatchEvent::Progress {
                group,
                progress: 0.0,
            });
        }
    }

    /// The worker of a re-fuse: fuses again from `record`, posting the
    /// progress and then the final state of `group` through `post`.
    fn fuse_again(
        group: GroupId,
        include: &[usize],
        settings: &StackSettings,
        record: &GroupRecord,
        post: &(dyn Fn(BatchEvent) + Sync),
        cancel: &CancelToken,
    ) {
        let last = std::sync::Mutex::new(0.0f32);
        let on_event = |event: GroupEvent| {
            let fraction = match event {
                GroupEvent::Preparing(progress) => 0.2 * progress.fraction(),
                GroupEvent::Fusing(progress) => 0.2 + 0.8 * progress.fraction(),
                _ => return,
            };
            let mut last_fraction = last.lock().unwrap_or_else(PoisonError::into_inner);
            if fraction > *last_fraction {
                *last_fraction = fraction;
                post(BatchEvent::Progress {
                    group,
                    progress: fraction,
                });
            }
        };
        let method = GroupPipeline::fusion_method(settings);
        match record.refuse(include, settings, &*method, &on_event, cancel) {
            Ok(output) => post(BatchEvent::State {
                group,
                state: GroupRunState::Done { output },
            }),
            Err(event) => {
                post(BatchEvent::Note {
                    group,
                    note: format!("re-fuse failed: {e}", e = event),
                });
                post(BatchEvent::State {
                    group,
                    state: GroupRunState::Done {
                        output: record.output.clone(),
                    },
                });
            }
        }
    }

    /// Stops the batch after the current frame operation; the groups end
    /// cancelled and no partial file is left.
    pub fn cancel_batch(&mut self) {
        self.batch_cancel.cancel();
    }

    /// Closes the wizard: before Processing, or after the batch has ended.
    pub fn close_wizard(&mut self) -> Result<(), SessionError> {
        let wizard = self.wizard.as_ref().ok_or(SessionError::NoWizard)?;
        if !wizard.can_close() {
            return Err(SessionError::BatchRunning);
        }
        self.discard_wizard();
        Ok(())
    }

    /// Drops the wizard and whatever its workers still post.
    fn discard_wizard(&mut self) {
        self.batch_cancel.cancel();
        self.records = Records::default();
        self.refusing.clear();
        self.wizard_epoch += 1;
        self.wizard = None;
    }

    /// The frame sources of `items`, made by the source factory from their paths.
    fn sources_of(&self, items: &[ItemId]) -> Vec<Arc<dyn FrameSource>> {
        items
            .iter()
            .filter_map(|&id| self.library.item(id))
            .map(|item| (self.source_factory)(&item.path))
            .collect()
    }

    /// Starts a worker that loads the thumbnail of every pending item and posts each one as an
    /// event.
    fn start_thumbnails(&mut self) {
        let jobs: Vec<(ItemId, PathBuf)> = self
            .library
            .items()
            .iter()
            .filter(|item| matches!(item.state, ItemState::Pending))
            .map(|item| (item.id, item.path.clone()))
            .collect();
        self.pending_thumbnails = jobs.len();
        if jobs.is_empty() {
            return;
        }
        let (sink, cancel, generation) = (self.inbox.clone(), self.cancel.clone(), self.generation);
        std::thread::spawn(move || {
            jobs.par_iter().for_each(|(id, path)| {
                if cancel.is_cancelled() {
                    return;
                }
                let thumbnail = ThumbnailLoader::load(path, THUMBNAIL_PIXELS)
                    .map_err(|error| error.to_string());
                sink.send(Tagged {
                    generation,
                    event: Event::Thumbnail(*id, thumbnail),
                });
            });
        });
    }

    /// Starts the grouping worker once grouping was asked for and every thumbnail has arrived.
    fn start_grouping_when_ready(&mut self) {
        if !self.grouping_wanted || self.pending_thumbnails > 0 {
            return;
        }
        self.grouping_wanted = false;
        self.grouping_running = true;
        self.grouping_run += 1;
        self.grouping_cancel = CancelToken::new();
        let (run, grouping_cancel) = (self.grouping_run, self.grouping_cancel.clone());
        let items: Vec<GroupingItem> = self
            .library
            .items()
            .iter()
            .filter_map(|item| match (&item.state, &item.metadata) {
                (ItemState::Ready(thumbnail), Some(metadata)) => Some(GroupingItem {
                    id: item.id,
                    path: item.path.clone(),
                    metadata: metadata.clone(),
                    thumbnail: thumbnail.clone(),
                }),
                _ => None,
            })
            .collect();
        let (sink, cancel, generation) = (self.inbox.clone(), grouping_cancel, self.generation);
        std::thread::spawn(move || {
            let progress = {
                let sink = sink.clone();
                move |fraction_progress: Progress| {
                    sink.send(Tagged {
                        generation,
                        event: Event::GroupingProgress(run, fraction_progress),
                    })
                }
            };
            let result = AutomaticGrouping::run(&items, &SiftVerifier::new(), &progress, &cancel)
                .map_err(|error| error.to_string());
            sink.send(Tagged {
                generation,
                event: Event::GroupingDone(run, result),
            });
        });
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.grouping_cancel.cancel();
        self.batch_cancel.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::Alignment;
    use crate::image::Rectangle;
    use crate::outlier::GroupAnalysis;

    /// Builds the records the tests store.
    struct RecordFixture;

    impl RecordFixture {
        /// A record with nothing in it but its output path.
        fn empty() -> GroupRecord {
            let crop = Rectangle {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            };
            GroupRecord {
                frames: Vec::new(),
                kept: Vec::new(),
                alignment: Alignment {
                    reference: 0,
                    transforms: Vec::new(),
                    sizes: Vec::new(),
                    crop,
                    pairs: Vec::new(),
                },
                links: Vec::new(),
                bridges: Vec::new(),
                analysis: GroupAnalysis {
                    frames: Vec::new(),
                    links: Vec::new(),
                },
                fused: Vec::new(),
                fused_transforms: Vec::new(),
                crop,
                output: PathBuf::from("kept.tif"),
            }
        }
    }

    /// A re-fuse still finds the record of a group after the records lock was poisoned.
    #[test]
    fn the_record_is_found_after_a_panic_while_the_records_are_locked() {
        let session = Session::new(Arc::new(|| {}));
        let records = session.records.clone();
        records
            .lock()
            .unwrap()
            .insert(GroupId(1), RecordFixture::empty());
        let records_clone = records.clone();
        let _ = std::thread::spawn(move || {
            let _guard = records_clone.lock().unwrap();
            panic!("a panic while the records are locked");
        })
        .join();
        assert!(records.is_poisoned());
        let record = session.record_of(GroupId(1)).expect("the record is kept");
        assert_eq!(record.output, PathBuf::from("kept.tif"));
    }
}
