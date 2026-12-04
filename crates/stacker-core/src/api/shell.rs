//! State the facade keeps beside the session: the question waiting for an
//! answer, the theme and thumbnail size, the last output of each group and
//! the alert of a failed navigation (design.md "Data Models").

use super::view::{AlertView, ConfirmKind, Confirmation, ThemeChoice};
use super::{Effect, GroupId, ItemId};
use crate::io::meta::kind_of;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Thumbnail width of the Thumbnails slider, in px (Browser AC 20).
pub const THUMBNAIL_MIN: u32 = 96;
pub const THUMBNAIL_MAX: u32 = 200;
pub const THUMBNAIL_STEP: u32 = 4;
const THUMBNAIL_DEFAULT: u32 = 132;

/// A group's stacked file and the frames it was made from; it is forgotten
/// when the group's members change (U12).
pub(super) struct StackedOutput {
    pub path: PathBuf,
    pub members: Vec<ItemId>,
}

pub(super) struct Shell {
    /// The question the user has not answered yet; its kind says what
    /// `Confirm` and `Dismiss` resume.
    pub confirmation: Option<Confirmation>,
    // Read by the wizard presenters and commands that follow.
    #[allow(dead_code)]
    pub wizard_minimized: bool,
    pub theme: ThemeChoice,
    pub thumbnail_size: u32,
    /// The last done output of each group, kept for the folder (U12).
    pub outputs: HashMap<GroupId, StackedOutput>,
    #[allow(dead_code)]
    pub left_out_expanded: HashSet<GroupId>,
    /// Cleared by the next successful navigation.
    pub alert: Option<AlertView>,
    /// Photos in each subfolder of the open folder, counted when it opened.
    pub folder_photos: HashMap<String, usize>,
}

impl Shell {
    pub fn new() -> Shell {
        Shell {
            confirmation: None,
            wizard_minimized: false,
            theme: ThemeChoice::Dark,
            thumbnail_size: THUMBNAIL_DEFAULT,
            outputs: HashMap::new(),
            left_out_expanded: HashSet::new(),
            alert: None,
            folder_photos: HashMap::new(),
        }
    }

    /// A new folder: what belonged to the old one goes.
    pub fn folder_opened(&mut self, dir: &Path, subdirs: &[String]) {
        self.folder_photos = subdirs
            .iter()
            .map(|name| (name.clone(), count_photos(&dir.join(name))))
            .collect();
        self.alert = None;
        self.outputs.clear();
        self.left_out_expanded.clear();
        self.wizard_minimized = false;
    }

    pub fn folder_failed(&mut self, name: &str, message: &str) {
        self.alert = Some(AlertView {
            title: format!("Couldn't open {name}"),
            message: message.to_owned(),
        });
    }

    /// Clamped to the slider's range and snapped to its step.
    pub fn set_thumbnail_size(&mut self, px: u32) {
        let px = px.clamp(THUMBNAIL_MIN, THUMBNAIL_MAX);
        let steps = (px - THUMBNAIL_MIN + THUMBNAIL_STEP / 2) / THUMBNAIL_STEP;
        self.thumbnail_size = (THUMBNAIL_MIN + steps * THUMBNAIL_STEP).min(THUMBNAIL_MAX);
    }

    pub fn record_output(&mut self, group: GroupId, path: PathBuf, members: Vec<ItemId>) {
        self.outputs.insert(group, StackedOutput { path, members });
    }

    pub fn reveal(&self, group: GroupId) -> Option<Effect> {
        self.outputs
            .get(&group)
            .map(|o| Effect::RevealPath(o.path.clone()))
    }
}

/// The supported images directly inside `dir`.
fn count_photos(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|e| e.path().is_file() && kind_of(&e.path()).is_some())
            .count()
    })
}

// The copy of the two questions; Browser AC 9 and 14.
pub(super) fn regroup_confirmation() -> Confirmation {
    Confirmation {
        kind: ConfirmKind::Regroup,
        title: "Regroup will replace your manual edits".into(),
        body: "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.".into(),
        cancel_label: "Keep my groups".into(),
        confirm_label: "Regroup".into(),
        destructive: true,
    }
}

pub(super) fn leave_confirmation(saved: &[String], cancelled: &[String]) -> Confirmation {
    let saved_text = if saved.is_empty() {
        "No group is saved yet.".to_owned()
    } else {
        format!("Saved: {}.", saved.join(", "))
    };
    Confirmation {
        kind: ConfirmKind::LeaveDuringBatch,
        title: "Cancel the stacking batch?".into(),
        body: format!(
            "{saved_text} Cancelled: {}. Nothing is written for them.",
            cancelled.join(", ")
        ),
        cancel_label: "Keep stacking".into(),
        confirm_label: "Cancel batch and leave".into(),
        destructive: true,
    }
}
