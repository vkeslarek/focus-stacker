//! The browser model: the directory listing, its items and their states.
//! Group editing lives in `groups`, selection and locks in `selection`.

mod groups;
mod selection;

pub use groups::{EditError, EditOp, Group};
pub use selection::SelectMode;

use crate::Result;
use crate::image::Rgba8;
use crate::io::metadata::{FileKind, FrameMetadata};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u32);

#[derive(Clone, Debug)]
pub enum ItemState {
    Pending,
    Ready(Arc<Rgba8>),
    /// The decoder's own message.
    Error(String),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: ItemId,
    pub path: PathBuf,
    pub file_name: String,
    /// `None` when the metadata could not be read; the item is then in the error state.
    pub metadata: Option<FrameMetadata>,
    pub state: ItemState,
    pub group: Option<GroupId>,
    /// Capture time, or the modification time when the metadata is unreadable.
    pub sort_time: i64,
}

/// One supported file found by `Listing::scan`.
#[derive(Clone, Debug)]
pub struct ListedFile {
    pub path: PathBuf,
    pub metadata: std::result::Result<FrameMetadata, String>,
    pub modified: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Listing {
    pub files: Vec<ListedFile>,
    pub subdirs: Vec<String>,
}

impl Listing {
    /// Lists the files of `folder` with a supported extension and its subdirectory
    /// names. Not recursive. A file whose metadata cannot be read is still listed.
    pub fn scan(folder: &Path) -> Result<Listing> {
        let mut listing = Listing::default();
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                listing.subdirs.push(name);
            } else if FileKind::of(&path).is_some() {
                let modified = std::fs::metadata(&path)?
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                let metadata = FrameMetadata::read(&path).map_err(|e| e.to_string());
                listing.files.push(ListedFile {
                    path,
                    metadata,
                    modified,
                });
            }
        }
        listing.subdirs.sort_by(|a, b| NaturalOrder::compare(a, b));
        Ok(listing)
    }
}

/// The order of file and folder names where letter case is ignored and digit runs compare by
/// value, so `frame2` comes before `frame10`.
pub struct NaturalOrder;

impl NaturalOrder {
    /// Case-insensitive comparison where digit runs compare by value.
    pub fn compare(a: &str, b: &str) -> Ordering {
        let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
        loop {
            match (a.peek().copied(), b.peek().copied()) {
                (None, None) => return Ordering::Equal,
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                    let run = |it: &mut std::iter::Peekable<std::str::Chars>| {
                        let mut digits = String::new();
                        while let Some(c) = it.next_if(char::is_ascii_digit) {
                            digits.push(c);
                        }
                        digits.trim_start_matches('0').to_owned()
                    };
                    let (da, db) = (run(&mut a), run(&mut b));
                    let ord = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                (Some(x), Some(y)) => {
                    let ord = x.to_lowercase().cmp(y.to_lowercase());
                    if ord != Ordering::Equal {
                        return ord;
                    }
                    a.next();
                    b.next();
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct Library {
    items: Vec<Item>,
    groups: Vec<Group>,
    subdirs: Vec<String>,
    next_group: u32,
    manually_edited: bool,
    selected_items: Vec<ItemId>,
    anchor: Option<ItemId>,
}

impl Library {
    /// Items sorted by (capture time, natural file name), all ungrouped,
    /// thumbnails pending. Files without readable metadata start in the error state.
    pub fn open(listing: Listing) -> Library {
        let mut files = listing.files;
        let key = |f: &ListedFile| f.metadata.as_ref().map_or(f.modified, |m| m.capture_time);
        let name = |f: &ListedFile| {
            f.path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        files.sort_by(|a, b| {
            key(a)
                .cmp(&key(b))
                .then_with(|| NaturalOrder::compare(&name(a), &name(b)))
        });
        let items = files
            .into_iter()
            .enumerate()
            .map(|(i, f)| {
                let (metadata, state) = match &f.metadata {
                    Ok(m) => (Some(m.clone()), ItemState::Pending),
                    Err(msg) => (None, ItemState::Error(msg.clone())),
                };
                Item {
                    id: ItemId(i as u32),
                    file_name: name(&f),
                    sort_time: key(&f),
                    path: f.path,
                    metadata,
                    state,
                    group: None,
                }
            })
            .collect();
        Library {
            items,
            groups: Vec::new(),
            subdirs: listing.subdirs,
            next_group: 1,
            manually_edited: false,
            selected_items: Vec::new(),
            anchor: None,
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.get(id.0 as usize)
    }

    pub fn ungrouped(&self) -> Vec<ItemId> {
        self.items
            .iter()
            .filter(|i| i.group.is_none())
            .map(|i| i.id)
            .collect()
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn subdirs(&self) -> &[String] {
        &self.subdirs
    }

    /// Shown when the listing has no supported image.
    pub fn empty_message(&self) -> Option<&'static str> {
        self.items.is_empty().then_some("No images in this folder")
    }

    /// A failure marks the item `Error(msg)` and removes it from its group.
    pub fn set_thumb(&mut self, id: ItemId, thumb: std::result::Result<Rgba8, String>) {
        let Some(item) = self.items.get_mut(id.0 as usize) else {
            return;
        };
        match thumb {
            Ok(img) => {
                if item.metadata.is_some() {
                    item.state = ItemState::Ready(Arc::new(img));
                }
            }
            Err(msg) => {
                item.state = ItemState::Error(msg);
                self.ungroup_items(&[id]);
            }
        }
    }
}
