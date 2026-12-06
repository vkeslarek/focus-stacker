//! The toolbar and status-bar sentences.

use super::*;

/// The sentences of the toolbar and the status bar.
pub struct StatusText;

impl StatusText {
    pub const UP_ONE_FOLDER: &str = "Up one folder";
    pub const OPEN_FOLDER: &str = "Open folder…";
    pub const GROUP_AUTOMATICALLY: &str = "Group Automatically";
    pub const GROUPING_BUTTON: &str = "Grouping…";
    pub const FOCUS_STACKING: &str = "Focus stacking";
    pub const PREFERENCES: &str = "Preferences";
    pub const THUMBNAILS: &str = "Thumbnails";

    /// "46%".
    pub fn percent(fraction: f32) -> String {
        format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0).round() as u32)
    }

    pub fn status_grouped(photos_n: usize, groups_n: usize, ungrouped: usize) -> String {
        format!(
            "{} · {} · {ungrouped} ungrouped",
            Plural::photos(photos_n),
            Plural::groups(groups_n)
        )
    }

    pub fn status_not_grouped(photos_n: usize) -> String {
        format!("{} · not grouped yet", Plural::photos(photos_n))
    }

    pub fn status_grouping(photos_n: usize) -> String {
        format!("{} · grouping…", Plural::photos(photos_n))
    }

    pub fn status_empty(folders: usize) -> String {
        format!(
            "No images · {}",
            Plural::count(folders, "folder", "folders")
        )
    }

    pub fn frames_selected(k: usize) -> String {
        format!("{} selected", Plural::frames(k))
    }
}
