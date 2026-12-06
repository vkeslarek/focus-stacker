//! The toolbar and status-bar sentences.

use super::*;

/// The sentences of the toolbar and the status bar.
pub struct StatusText;

impl StatusText {
    /// The label of the button that opens the parent folder.
    pub const UP_ONE_FOLDER: &str = "Up one folder";
    /// The label of the button that picks a folder.
    pub const OPEN_FOLDER: &str = "Open folder…";
    /// The label of the grouping button when idle.
    pub const GROUP_AUTOMATICALLY: &str = "Group Automatically";
    /// The label of the grouping button while grouping runs.
    pub const GROUPING_BUTTON: &str = "Grouping…";
    /// The label of the Focus stacking action.
    pub const FOCUS_STACKING: &str = "Focus stacking";
    /// The label of the action that unchecks every group.
    pub const UNCHECK_ALL: &str = "Uncheck all";
    /// The label of the Preferences button.
    pub const PREFERENCES: &str = "Preferences";
    /// The label of the thumbnail slider.
    pub const THUMBNAILS: &str = "Thumbnails";

    /// "46%".
    pub fn percent(fraction: f32) -> String {
        format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0).round() as u32)
    }

    /// The status of a grouped folder: photos, groups and ungrouped photos.
    pub fn status_grouped(photo_count: usize, group_count: usize, ungrouped: usize) -> String {
        format!(
            "{} · {} · {ungrouped} ungrouped",
            Plural::photos(photo_count),
            Plural::groups(group_count)
        )
    }

    /// The status of a folder that has not been grouped.
    pub fn status_not_grouped(photo_count: usize) -> String {
        format!("{} · not grouped yet", Plural::photos(photo_count))
    }

    /// The status while grouping runs.
    pub fn status_grouping(photo_count: usize) -> String {
        format!("{} · grouping…", Plural::photos(photo_count))
    }

    /// The status of a folder with no images, with the subfolder count.
    pub fn status_empty(folders: usize) -> String {
        format!(
            "No images · {}",
            Plural::count(folders, "folder", "folders")
        )
    }

    /// The count of selected frames, such as `3 frames selected`.
    pub fn frames_selected(count: usize) -> String {
        format!("{} selected", Plural::frames(count))
    }
}
