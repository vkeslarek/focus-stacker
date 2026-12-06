//! The browser model: the directory listing, its items and their states.
//! Group editing lives in `groups`, selection and locks in `selection`.

mod groups;
mod selection;

pub use groups::{EditError, EditOperation, Group};
pub use selection::SelectMode;

use crate::Result;
use crate::image::Rgba8;
use crate::io::metadata::{FileKind, FrameMetadata};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The id of an item: its index in the listing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemId(pub u32);

/// The id of a group; ids are not reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u32);

/// Where an item stands in thumbnail loading.
#[derive(Clone, Debug)]
pub enum ItemState {
    /// The thumbnail is not ready yet.
    Pending,
    /// The thumbnail is ready.
    Ready(Arc<Rgba8>),
    /// The decoder's own message.
    Error(String),
}

/// One photo of the folder.
#[derive(Clone, Debug)]
pub struct Item {
    /// The id of the item.
    pub id: ItemId,
    /// The path of the file.
    pub path: PathBuf,
    /// The name of the file.
    pub file_name: String,
    /// `None` when the metadata could not be read; the item is then in the error state.
    pub metadata: Option<FrameMetadata>,
    /// The state of the thumbnail.
    pub state: ItemState,
    /// The group the item belongs to, if any.
    pub group: Option<GroupId>,
    /// Capture time, or the modification time when the metadata is unreadable.
    pub sort_time: i64,
}

/// One supported file found by `Listing::scan`.
#[derive(Clone, Debug)]
pub struct ListedFile {
    /// The path of the file.
    pub path: PathBuf,
    /// The metadata of the file, or the message of the failure to read it.
    pub metadata: std::result::Result<FrameMetadata, String>,
    /// The modification time in seconds since the epoch.
    pub modified: i64,
}

/// The supported files of a folder and the names of its subfolders.
#[derive(Clone, Debug, Default)]
pub struct Listing {
    /// The supported files, in directory order.
    pub files: Vec<ListedFile>,
    /// The names of the subfolders.
    pub subdirectories: Vec<String>,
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
                listing.subdirectories.push(name);
            } else if FileKind::of(&path).is_some() {
                let modified = std::fs::metadata(&path)?
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |duration| duration.as_secs() as i64);
                let metadata = FrameMetadata::read(&path).map_err(|error| error.to_string());
                listing.files.push(ListedFile {
                    path,
                    metadata,
                    modified,
                });
            }
        }
        listing
            .subdirectories
            .sort_by(|first, second| NaturalOrder::compare(first, second));
        Ok(listing)
    }
}

/// The order of file and folder names where letter case is ignored and digit runs compare by
/// value, so `frame2` comes before `frame10`.
pub struct NaturalOrder;

impl NaturalOrder {
    /// Case-insensitive comparison where digit runs compare by value.
    pub fn compare(left: &str, right: &str) -> Ordering {
        let (mut left, mut right) = (left.chars().peekable(), right.chars().peekable());
        loop {
            match (left.peek().copied(), right.peek().copied()) {
                (None, None) => return Ordering::Equal,
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                    let run = |characters: &mut std::iter::Peekable<std::str::Chars>| {
                        let mut digits = String::new();
                        while let Some(digit) = characters.next_if(char::is_ascii_digit) {
                            digits.push(digit);
                        }
                        digits.trim_start_matches('0').to_owned()
                    };
                    let (left_digits, right_digits) = (run(&mut left), run(&mut right));
                    let order = left_digits
                        .len()
                        .cmp(&right_digits.len())
                        .then_with(|| left_digits.cmp(&right_digits));
                    if order != Ordering::Equal {
                        return order;
                    }
                }
                (Some(x), Some(y)) => {
                    let order = x.to_lowercase().cmp(y.to_lowercase());
                    if order != Ordering::Equal {
                        return order;
                    }
                    left.next();
                    right.next();
                }
            }
        }
    }
}

/// The model the browser shows: the items of a folder, their groups and the selection.
#[derive(Debug)]
pub struct Library {
    items: Vec<Item>,
    groups: Vec<Group>,
    subdirectories: Vec<String>,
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
        let key = |file: &ListedFile| {
            file.metadata
                .as_ref()
                .map_or(file.modified, |metadata_value| metadata_value.capture_time)
        };
        let name = |file: &ListedFile| {
            file.path
                .file_name()
                .map(|name_part| name_part.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        files.sort_by(|first, second| {
            key(first)
                .cmp(&key(second))
                .then_with(|| NaturalOrder::compare(&name(first), &name(second)))
        });
        let items = files
            .into_iter()
            .enumerate()
            .map(|(index, file)| {
                let (metadata, state) = match &file.metadata {
                    Ok(metadata_value) => (Some(metadata_value.clone()), ItemState::Pending),
                    Err(message) => (None, ItemState::Error(message.clone())),
                };
                Item {
                    id: ItemId(index as u32),
                    file_name: name(&file),
                    sort_time: key(&file),
                    path: file.path,
                    metadata,
                    state,
                    group: None,
                }
            })
            .collect();
        Library {
            items,
            groups: Vec::new(),
            subdirectories: listing.subdirectories,
            next_group: 1,
            manually_edited: false,
            selected_items: Vec::new(),
            anchor: None,
        }
    }

    /// Every item, in listing order.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The item with `id`, if it exists.
    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.get(id.0 as usize)
    }

    /// The ids of the items that belong to no group.
    pub fn ungrouped(&self) -> Vec<ItemId> {
        self.items
            .iter()
            .filter(|item| item.group.is_none())
            .map(|item| item.id)
            .collect()
    }

    /// Every group, in creation order.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The names of the subfolders of the folder.
    pub fn subdirectories(&self) -> &[String] {
        &self.subdirectories
    }

    /// Shown when the listing has no supported image.
    pub fn empty_message(&self) -> Option<&'static str> {
        self.items.is_empty().then_some("No images in this folder")
    }

    /// A failure marks the item `Error(msg)` and removes it from its group.
    pub fn set_thumbnail(&mut self, id: ItemId, thumbnail: std::result::Result<Rgba8, String>) {
        let Some(item) = self.items.get_mut(id.0 as usize) else {
            return;
        };
        match thumbnail {
            Ok(image) => {
                if item.metadata.is_some() {
                    item.state = ItemState::Ready(Arc::new(image));
                }
            }
            Err(message) => {
                item.state = ItemState::Error(message);
                self.ungroup_items(&[id]);
            }
        }
    }
}
