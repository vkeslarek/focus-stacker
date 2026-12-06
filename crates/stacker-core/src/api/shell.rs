//! State the facade keeps beside the session: the question waiting for an
//! answer, the theme and thumbnail size, the last output of each group and
//! the alert of a failed navigation (design.md "Data Models").

use super::present::text::BrowserText;
use super::view::{AlertView, Confirmation, ThemeChoice};
use super::{Effect, GroupId, ItemId};
use crate::io::metadata::FileKind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The smallest thumbnail width of the slider, in pixels (Browser AC 20).
pub const THUMBNAIL_MINIMUM: u32 = 96;
/// The largest thumbnail width of the slider, in pixels.
pub const THUMBNAIL_MAXIMUM: u32 = 200;
/// The step of the thumbnail slider, in pixels.
pub const THUMBNAIL_STEP: u32 = 4;
/// The thumbnail width a new session starts with, in pixels.
const THUMBNAIL_DEFAULT: u32 = 132;

/// A group's stacked file and the frames it was made from; it is forgotten
/// when the group's members change (U12).
pub(super) struct StackedOutput {
    /// The stacked file.
    pub path: PathBuf,
    /// The members of the group when the file was made.
    pub members: Vec<ItemId>,
}

/// What the facade keeps beside the session: the question waiting for an answer, the theme, the
/// thumbnail size, the outputs and the alert.
pub(super) struct Shell {
    /// The question the user has not answered yet; its kind says what
    /// `Confirm` and `Dismiss` resume.
    pub confirmation: Option<Confirmation>,
    /// Whether the wizard is hidden behind the batch bar.
    pub wizard_minimized: bool,
    /// The colour theme.
    pub theme: ThemeChoice,
    /// The thumbnail width in pixels.
    pub thumbnail_size: u32,
    /// The last done output of each group, kept for the folder (U12).
    pub outputs: HashMap<GroupId, StackedOutput>,
    /// Groups whose "Frames left out" disclosure the user flipped; the first
    /// done group is open until it is flipped (Wizard AC 16).
    pub left_out_expanded: HashSet<GroupId>,
    /// Groups a re-fuse is running for: a fusing group in this set shows
    /// "Re-fusing" with its alignment reused (Wizard AC 17).
    pub refusing: HashSet<GroupId>,
    /// Cleared by the next successful navigation.
    pub alert: Option<AlertView>,
    /// Photos in each subfolder of the open folder, counted when it opened; `None` when the
    /// subfolder could not be read.
    pub folder_photos: HashMap<String, Option<usize>>,
}

impl Shell {
    /// The state of a new session: dark theme, default thumbnail size, nothing pending.
    pub fn new() -> Shell {
        Shell {
            confirmation: None,
            wizard_minimized: false,
            theme: ThemeChoice::Dark,
            thumbnail_size: THUMBNAIL_DEFAULT,
            outputs: HashMap::new(),
            left_out_expanded: HashSet::new(),
            refusing: HashSet::new(),
            alert: None,
            folder_photos: HashMap::new(),
        }
    }

    /// A new folder: what belonged to the old one goes.
    pub fn folder_opened(&mut self, directory: &Path, subdirectories: &[String]) {
        self.folder_photos = subdirectories
            .iter()
            .map(|name| (name.clone(), Self::count_photos(&directory.join(name))))
            .collect();
        self.alert = None;
        self.outputs.clear();
        self.left_out_expanded.clear();
        self.refusing.clear();
        self.wizard_minimized = false;
    }

    /// Sets the alert for the folder `name` that could not be opened, with `message`.
    pub fn folder_failed(&mut self, name: &str, message: &str) {
        self.alert = Some(AlertView {
            title: BrowserText::could_not_open(name),
            message: message.to_owned(),
        });
    }

    /// Clamped to the slider's range and snapped to its step.
    pub fn set_thumbnail_size(&mut self, pixels: u32) {
        let pixels = pixels.clamp(THUMBNAIL_MINIMUM, THUMBNAIL_MAXIMUM);
        let steps = (pixels - THUMBNAIL_MINIMUM + THUMBNAIL_STEP / 2) / THUMBNAIL_STEP;
        self.thumbnail_size = (THUMBNAIL_MINIMUM + steps * THUMBNAIL_STEP).min(THUMBNAIL_MAXIMUM);
    }

    /// Remembers the stacked file of `group` and the members it was made from.
    pub fn record_output(&mut self, group: GroupId, path: PathBuf, members: Vec<ItemId>) {
        self.outputs.insert(group, StackedOutput { path, members });
    }

    /// The effect that shows the stacked file of `group`, or `None` when it has none.
    pub fn reveal(&self, group: GroupId) -> Option<Effect> {
        self.outputs
            .get(&group)
            .map(|output| Effect::RevealPath(output.path.clone()))
    }

    /// The supported images directly inside `directory`, or `None` when it cannot be read.
    fn count_photos(directory: &Path) -> Option<usize> {
        let entries = std::fs::read_dir(directory).ok()?;
        Some(
            entries
                .flatten()
                .filter(|entry| entry.path().is_file() && FileKind::of(&entry.path()).is_some())
                .count(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::present::text::BrowserText;

    /// A subfolder that cannot be read has no photo count, and its tile says so.
    #[test]
    fn a_missing_subfolder_has_no_photo_count() {
        let mut shell = Shell::new();
        shell.folder_opened(
            Path::new("/nonexistent/focus-stacker"),
            &["Gone".to_string()],
        );
        assert_eq!(shell.folder_photos.get("Gone"), Some(&None));
        assert_eq!(BrowserText::folder_details(None), "Can't read folder");
    }
}
