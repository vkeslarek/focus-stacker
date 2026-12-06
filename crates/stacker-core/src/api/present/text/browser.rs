//! The folder tiles, cards, empty state, group sections and selection bar sentences.

use super::*;
use std::path::Path;

/// The sentences of the folder tiles, the cards, the empty state, the group sections and the selection bar.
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

    /// The meta line of a folder tile (AD-017).
    pub fn folder_details(photo_count: usize) -> String {
        Plural::photos(photo_count)
    }

    pub fn loading_title(count: usize) -> String {
        format!("{}, nothing grouped yet", Plural::photos(count))
    }

    pub const LOADING_BODY: &str = "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.";
    pub const LOADING_PREVIEWS: &str = "Loading previews";

    pub fn counter(done: usize, total: usize) -> String {
        format!("{done} / {total}")
    }

    pub fn grouping_title(count: usize) -> String {
        format!("Grouping {}…", Plural::photos(count))
    }

    pub const GROUPING_BODY: &str =
        "Comparing capture times and framing. Keep browsing while the folder is grouped.";
    pub const STOP: &str = "Stop";

    pub const EMPTY_TITLE: &str = "No images in this folder";
    pub const EMPTY_BODY: &str = "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.";

    pub fn could_not_open(folder: &str) -> String {
        format!("Couldn't open {folder}")
    }

    pub fn could_not_decode(file: &str) -> String {
        format!("Couldn't decode {file}")
    }

    pub const UNGROUPED: &str = "Ungrouped";
    pub const LOCKED_NOTE: &str = "Locked while stacking";
    pub const DELETE_GROUP: &str = "Delete group";
    pub const DELETE_GROUP_TOOLTIP: &str = "Delete group (frames go back to Ungrouped)";
    pub const LOCKED_DELETE_TOOLTIP: &str = "Locked while this group is in the stacking batch";

    /// A group name as the library numbers new groups: "Group 2". Test-only: the library names groups.
    #[cfg(test)]
    pub fn group_name(number: u32) -> String {
        format!("Group {n}", n = number)
    }

    /// The accessible label of a group's checkbox.
    pub fn select_group(name: &str) -> String {
        format!("Select {name}")
    }

    pub fn range(first: &str, last: &str) -> String {
        format!("{first} – {last}")
    }

    pub fn show_file(name: &str) -> String {
        format!("Show {name}")
    }

    pub const NEW_GROUP_FROM_SELECTION: &str = "New group from selection";
    pub const REMOVE_FROM_GROUP: &str = "Remove from group";
    pub const CLEAR_SELECTION: &str = "Clear selection";

    pub fn drag_caption(count: usize, group: &str) -> String {
        format!("Move {} to {group}", Plural::frames(count))
    }

    pub fn drop_hint(count: usize, group: &str) -> String {
        format!("Drop to add {} to {group}", Plural::frames(count))
    }
}
