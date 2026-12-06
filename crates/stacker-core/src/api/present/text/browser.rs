//! The folder tiles, cards, empty state, group sections and selection bar sentences.

use super::*;
use std::path::Path;

/// The sentences of the folder tiles, the cards, the empty state, the group sections and the
/// selection bar.
pub struct BrowserText;

impl BrowserText {
    /// A path as the user reads it: the home directory is `~` (U14).
    pub fn display_path(path: &Path, home: Option<&Path>) -> String {
        match home.and_then(|home_path| path.strip_prefix(home_path).ok()) {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Some(rest) => format!("~/{}", rest.display()),
            None => path.display().to_string(),
        }
    }

    /// The meta line of a folder tile that cannot be read.
    pub const FOLDER_UNREADABLE: &str = "Can't read folder";

    /// The meta line of a folder tile (AD-017): the photo count, or that the folder cannot be
    /// read when `photo_count` is `None`.
    pub fn folder_details(photo_count: Option<usize>) -> String {
        match photo_count {
            Some(count) => Plural::photos(count),
            None => Self::FOLDER_UNREADABLE.into(),
        }
    }

    /// The heading of the card shown while previews load, with the photo count.
    pub fn loading_title(count: usize) -> String {
        format!("{}, nothing grouped yet", Plural::photos(count))
    }

    /// The text of the card shown while previews load.
    pub const LOADING_BODY: &str = "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.";
    /// The label of the progress of the previews.
    pub const LOADING_PREVIEWS: &str = "Loading previews";

    /// The count of finished of total, such as `21 / 93`.
    pub fn counter(done: usize, total: usize) -> String {
        format!("{done} / {total}")
    }

    /// The heading of the card shown while grouping runs, with the photo count.
    pub fn grouping_title(count: usize) -> String {
        format!("Grouping {}…", Plural::photos(count))
    }

    /// The text of the card shown while grouping runs.
    pub const GROUPING_BODY: &str =
        "Comparing capture times and framing. Keep browsing while the folder is grouped.";
    /// The label of the button that stops grouping.
    pub const STOP: &str = "Stop";

    /// The heading of the empty state.
    pub const EMPTY_TITLE: &str = "No images in this folder";
    /// The text of the empty state.
    pub const EMPTY_BODY: &str = "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.";

    /// The heading of the alert for a folder that could not be opened.
    pub fn could_not_open(folder: &str) -> String {
        format!("Couldn't open {folder}")
    }

    /// The heading of the error of a file that could not be decoded.
    pub fn could_not_decode(file: &str) -> String {
        format!("Couldn't decode {file}")
    }

    /// The title of the section of photos in no group.
    pub const UNGROUPED: &str = "Ungrouped";
    /// The note of a group that is locked by the batch.
    pub const LOCKED_NOTE: &str = "Locked while stacking";
    /// The label of the button that deletes a group.
    pub const DELETE_GROUP: &str = "Delete group";
    /// The tooltip of the delete button.
    pub const DELETE_GROUP_TOOLTIP: &str = "Delete group (frames go back to Ungrouped)";
    /// The tooltip of the delete button of a locked group.
    pub const LOCKED_DELETE_TOOLTIP: &str = "Locked while this group is in the stacking batch";

    /// A group name as the library numbers new groups: "Group 2". Test-only: the library names
    /// groups.
    #[cfg(test)]
    pub fn group_name(number: u32) -> String {
        format!("Group {n}", n = number)
    }

    /// The accessible label of a group's checkbox.
    pub fn select_group(name: &str) -> String {
        format!("Select {name}")
    }

    /// The range of a group, from its first file name to its last.
    pub fn range(first: &str, last: &str) -> String {
        format!("{first} – {last}")
    }

    /// The label of the button that shows the stacked file `name`.
    pub fn show_file(name: &str) -> String {
        format!("Show {name}")
    }

    /// The label of the button that makes a group of the selection.
    pub const NEW_GROUP_FROM_SELECTION: &str = "New group from selection";
    /// The label of the button that takes the selection out of its groups.
    pub const REMOVE_FROM_GROUP: &str = "Remove from group";
    /// The label of the button that clears the selection.
    pub const CLEAR_SELECTION: &str = "Clear selection";

    /// The caption of the drag ghost: how many frames move to which group.
    pub fn drag_caption(count: usize, group: &str) -> String {
        format!("Move {} to {group}", Plural::frames(count))
    }

    /// The hint on the target group while frames are dragged over it.
    pub fn drop_hint(count: usize, group: &str) -> String {
        format!("Drop to add {} to {group}", Plural::frames(count))
    }
}
