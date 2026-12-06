//! `stacker_core::api` - the only surface the UI uses. Commands go in, owned
//! view-data and change notifications come out; no worker type escapes.

mod present;
mod shell;
pub mod view;
mod wizard_commands;

use crate::library::{EditError, EditOp, ItemState};
use crate::session::{GroupOutcome, NavOutcome, Session};
use crate::stack::batch::GroupRunState;
use present::text::BrowserText;
use shell::Shell;
use std::path::PathBuf;
use std::sync::Arc;

pub use crate::library::{GroupId, ItemId, SelectMode};
pub use crate::platform::Os;
pub use view::*;

/// Versions of the native libraries that are loaded (`--version`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryVersions {
    pub libraw: String,
    pub libvips: String,
    pub opencv: String,
}

/// Reads the versions from the loaded libraries, not from the headers.
pub fn library_versions() -> LibraryVersions {
    LibraryVersions {
        libraw: crate::ffi::libraw::LibRaw::version(),
        libvips: crate::ffi::vips::Vips::version(),
        opencv: crate::image::OpenCv::version(),
    }
}

/// Called from worker threads when `Stacker::pump` has work.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

pub struct Stacker {
    session: Session,
    shell: Shell,
    /// The home directory, shown as `~` (U14).
    home: Option<PathBuf>,
    revision: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    // Navigation (guarded: a running batch yields NeedsConfirmation(LeaveDuringBatch))
    OpenFolder(PathBuf),
    OpenParent,
    OpenSubfolder(String),
    // Grouping
    GroupAutomatically,
    StopGrouping,
    // The pending confirmation
    Confirm,
    Dismiss,
    // Selection and editing
    SelectItem {
        /// The item the selection change applies to.
        item: ItemId,
        /// How the change combines with the current selection.
        mode: SelectMode,
    },
    ClearSelection,
    SetGroupChecked {
        /// The group whose check box changed.
        group: GroupId,
        /// Whether the group is now checked for stacking.
        checked: bool,
    },
    NewGroupFromSelection,
    RemoveSelectionFromGroup,
    /// Moves the selection when `dragged` is selected.
    DropOnGroup {
        /// The item the user dragged.
        dragged: ItemId,
        /// The group the item was dropped on.
        group: GroupId,
    },
    DeleteGroup(GroupId),
    RevealGroupOutput(GroupId),
    // Preferences (session only)
    SetThumbnailSize(u32),
    SetTheme(ThemeChoice),
    // Wizard
    OpenWizard,
    CloseWizard,
    MinimizeWizard,
    RestoreWizard,
    SetFrameOn {
        /// The group the frame belongs to.
        group: GroupId,
        /// The frame to switch.
        item: ItemId,
        /// Whether the frame takes part in the stack.
        on: bool,
    },
    Next,
    Back,
    SetTransform(TransformChoice),
    SetFusion(FusionChoice),
    /// Clamped to the core range, snapped to its step.
    SetParam {
        /// The setting to change.
        key: ParamKey,
        /// The new value of the setting.
        value: f64,
    },
    ResetParams,
    StartStacking,
    CancelBatch,
    SetGroupFrames {
        /// The group whose frames the action applies to.
        group: GroupId,
        /// The quick action to apply to the frames of the group.
        op: FramesOp,
    },
    /// The "Frames left out" disclosure.
    ToggleLeftOut(GroupId),
    /// Excluded frames only (AD-010); wraps `Session::reinclude`.
    SetFrameUsed {
        /// The group the frame belongs to.
        group: GroupId,
        /// The frame the check left out.
        item: ItemId,
        /// Whether the frame is used again in the next fuse.
        used: bool,
    },
    Refuse(GroupId),
    RevealOutput(GroupId),
    OpenOutputFolder,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Done,
    NeedsConfirmation(Confirmation),
    Effect(Effect),
}

/// A platform action the UI runs; the core never calls the platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    RevealPath(PathBuf),
    OpenPath(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    NoFolder,
    FolderUnreadable(String),
    NoGroupSelected,
    WizardOpen,
    NoWizard,
    BatchRunning,
    WrongStep,
    Blocked(String),
    GroupLocked(GroupId),
    ItemNotDecodable(ItemId),
    UnknownItem(ItemId),
    UnknownGroup(GroupId),
    NoConfirmation,
    NothingToRefuse(GroupId),
    NoOutput(GroupId),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::NoFolder => write!(f, "No folder is open."),
            ApiError::FolderUnreadable(m) => write!(f, "The folder cannot be read: {m}."),
            ApiError::NoGroupSelected => write!(f, "No group is selected."),
            ApiError::WizardOpen => write!(f, "The stacking wizard is already open."),
            ApiError::NoWizard => write!(f, "The stacking wizard is not open."),
            ApiError::BatchRunning => write!(f, "The stacking batch is still running."),
            ApiError::WrongStep => write!(f, "That is not possible on this wizard step."),
            ApiError::Blocked(m) => write!(f, "{m}."),
            ApiError::GroupLocked(_) => write!(f, "The group is locked while it is stacked."),
            ApiError::ItemNotDecodable(_) => {
                write!(f, "A file that cannot be decoded cannot be grouped.")
            }
            ApiError::UnknownItem(_) => write!(f, "That photo is not in this folder."),
            ApiError::UnknownGroup(_) => write!(f, "That group no longer exists."),
            ApiError::NoConfirmation => write!(f, "Nothing is waiting for an answer."),
            ApiError::NothingToRefuse(_) => write!(f, "The group has no change to fuse again."),
            ApiError::NoOutput(_) => write!(f, "The group has no stacked file yet."),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<EditError> for ApiError {
    fn from(e: EditError) -> Self {
        match e {
            EditError::ItemNotDecodable(i) => ApiError::ItemNotDecodable(i),
            EditError::UnknownItem(i) => ApiError::UnknownItem(i),
            EditError::UnknownGroup(g) => ApiError::UnknownGroup(g),
            EditError::NoItems => ApiError::Blocked("No frames are selected".into()),
            EditError::GroupLocked(g) => ApiError::GroupLocked(g),
        }
    }
}

impl Stacker {
    /// `waker` is called from worker threads whenever `pump` has work.
    pub fn new(waker: Waker) -> Stacker {
        Stacker {
            session: Session::new(waker),
            shell: Shell::new(),
            home: std::env::var_os("HOME").map(PathBuf::from),
            revision: 0,
        }
    }

    /// Drains worker events; true when any view changed. Call on the UI thread.
    pub fn pump(&mut self) -> bool {
        let changed = self.session.pump();
        if changed {
            self.remember_outputs();
            self.forget_finished_refuses();
            self.forget_stale_outputs();
            self.revision += 1;
        }
        changed
    }

    /// Increments whenever any view may have changed (pump or execute).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// A refused command returns its error and changes nothing.
    pub fn execute(&mut self, command: Command) -> Result<Outcome, ApiError> {
        let outcome = self.run(command)?;
        self.forget_finished_refuses();
        self.forget_stale_outputs();
        self.revision += 1;
        Ok(outcome)
    }

    fn run(&mut self, command: Command) -> Result<Outcome, ApiError> {
        match command {
            Command::OpenFolder(dir) => self.open_folder(&dir),
            Command::OpenParent => {
                let parent = self
                    .session
                    .current_dir()
                    .ok_or(ApiError::NoFolder)?
                    .parent()
                    .map(|p| p.to_path_buf())
                    .ok_or(ApiError::NoFolder)?;
                self.open_folder(&parent)
            }
            Command::OpenSubfolder(name) => {
                let dir = self.session.current_dir().ok_or(ApiError::NoFolder)?;
                if !self.session.library().subdirs().contains(&name) {
                    return Err(ApiError::Blocked(format!("There is no folder {name}")));
                }
                let dir = dir.join(name);
                self.open_folder(&dir)
            }
            Command::SelectItem { item, mode } => {
                self.check_item_unlocked(item)?;
                self.session.select_item(item, mode);
                Ok(Outcome::Done)
            }
            Command::ClearSelection => {
                self.session.clear_selection();
                Ok(Outcome::Done)
            }
            Command::SetGroupChecked { group, checked } => {
                let g = self
                    .session
                    .library()
                    .group(group)
                    .ok_or(ApiError::UnknownGroup(group))?;
                if g.locked {
                    return Err(ApiError::GroupLocked(group));
                }
                self.session.select_group(group, checked);
                Ok(Outcome::Done)
            }
            Command::NewGroupFromSelection => {
                let items = self.session.library().selected_items().to_vec();
                self.edit(EditOp::CreateGroup { items })
            }
            Command::RemoveSelectionFromGroup => {
                let items = self.session.library().selected_items().to_vec();
                self.edit(EditOp::RemoveFromGroup { items })
            }
            Command::DropOnGroup { dragged, group } => {
                let selected = self.session.library().selected_items();
                let items = if selected.contains(&dragged) {
                    selected.to_vec()
                } else {
                    vec![dragged]
                };
                self.edit(EditOp::MoveToGroup { items, group })
            }
            Command::DeleteGroup(group) => self.edit(EditOp::DeleteGroup { group }),
            Command::GroupAutomatically => {
                if self.session.current_dir().is_none() {
                    return Err(ApiError::NoFolder);
                }
                match self.session.group_automatically() {
                    GroupOutcome::Started => Ok(Outcome::Done),
                    GroupOutcome::NeedsConfirmation => {
                        self.ask(present::dialogs::DialogPresenter::regroup())
                    }
                }
            }
            Command::StopGrouping => {
                if !self.session.grouping_running() {
                    return Err(ApiError::Blocked("Grouping is not running".into()));
                }
                self.session.stop_grouping();
                Ok(Outcome::Done)
            }
            Command::Confirm => {
                let held = self
                    .shell
                    .confirmation
                    .take()
                    .ok_or(ApiError::NoConfirmation)?;
                match held.kind {
                    ConfirmKind::Regroup => {
                        self.session.confirm_regroup();
                        Ok(Outcome::Done)
                    }
                    ConfirmKind::LeaveDuringBatch => match self.session.resolve_navigation(true) {
                        Some(nav) => self.navigated(nav),
                        None => Ok(Outcome::Done),
                    },
                }
            }
            Command::Dismiss => {
                let held = self
                    .shell
                    .confirmation
                    .take()
                    .ok_or(ApiError::NoConfirmation)?;
                if held.kind == ConfirmKind::LeaveDuringBatch {
                    self.session.resolve_navigation(false);
                }
                Ok(Outcome::Done)
            }
            Command::RevealGroupOutput(group) | Command::RevealOutput(group) => {
                if self.session.library().group(group).is_none()
                    && !self.shell.outputs.contains_key(&group)
                {
                    return Err(ApiError::UnknownGroup(group));
                }
                self.shell
                    .reveal(group)
                    .map(Outcome::Effect)
                    .ok_or(ApiError::NoOutput(group))
            }
            Command::OpenOutputFolder => {
                let dir = self.session.current_dir().ok_or(ApiError::NoFolder)?;
                Ok(Outcome::Effect(Effect::OpenPath(dir.join("stacked"))))
            }
            Command::SetThumbnailSize(px) => {
                self.shell.set_thumbnail_size(px);
                Ok(Outcome::Done)
            }
            Command::SetTheme(theme) => {
                self.shell.theme = theme;
                Ok(Outcome::Done)
            }
            wizard @ (Command::OpenWizard
            | Command::CloseWizard
            | Command::MinimizeWizard
            | Command::RestoreWizard
            | Command::SetFrameOn { .. }
            | Command::Next
            | Command::Back
            | Command::SetTransform(_)
            | Command::SetFusion(_)
            | Command::SetParam { .. }
            | Command::ResetParams
            | Command::StartStacking
            | Command::CancelBatch
            | Command::SetGroupFrames { .. }
            | Command::ToggleLeftOut(_)
            | Command::SetFrameUsed { .. }
            | Command::Refuse(_)) => self.run_wizard(wizard),
        }
    }

    fn open_folder(&mut self, dir: &std::path::Path) -> Result<Outcome, ApiError> {
        match self.session.open_dir(dir) {
            NavOutcome::ConfirmCancelBatch => self.ask(
                present::dialogs::DialogPresenter::leave_during_batch(&self.session),
            ),
            nav => {
                self.shell.confirmation = None;
                self.navigated_to(nav, dir)
            }
        }
    }

    fn navigated(&mut self, nav: NavOutcome) -> Result<Outcome, ApiError> {
        let dir = self
            .session
            .current_dir()
            .map(|d| d.to_path_buf())
            .unwrap_or_default();
        self.navigated_to(nav, &dir)
    }

    fn navigated_to(
        &mut self,
        nav: NavOutcome,
        dir: &std::path::Path,
    ) -> Result<Outcome, ApiError> {
        match nav {
            NavOutcome::Opened => {
                self.shell
                    .folder_opened(dir, self.session.library().subdirs());
                Ok(Outcome::Done)
            }
            NavOutcome::Failed(message) => {
                let name = dir.file_name().map_or_else(
                    || dir.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                self.shell.folder_failed(&name, &message);
                Err(ApiError::FolderUnreadable(message))
            }
            // Only `open_dir` answers this and the caller handled it.
            NavOutcome::ConfirmCancelBatch => Err(ApiError::BatchRunning),
        }
    }

    /// Holds `confirmation` until `Confirm` or `Dismiss` answers it.
    fn ask(&mut self, confirmation: Confirmation) -> Result<Outcome, ApiError> {
        self.shell.confirmation = Some(confirmation.clone());
        Ok(Outcome::NeedsConfirmation(confirmation))
    }

    /// A group whose members changed no longer shows "Stacked" (U12).
    fn forget_stale_outputs(&mut self) {
        let library = self.session.library();
        self.shell
            .outputs
            .retain(|id, o| library.group(*id).is_some_and(|g| g.members == o.members));
    }

    /// Keeps the output of every group whose run is done.
    fn remember_outputs(&mut self) {
        let Some(batch) = self.session.wizard().and_then(|w| w.batch()) else {
            return;
        };
        for run in &batch.groups {
            if let GroupRunState::Done { output } = &run.state
                && let Some(group) = self.session.library().group(run.group)
            {
                self.shell
                    .record_output(run.group, output.clone(), group.members.clone());
            }
        }
    }

    /// What the browser window shows now.
    pub fn browser(&self) -> BrowserView {
        present::browser::BrowserPresenter::browser(
            &self.session,
            &self.shell,
            self.home.as_deref(),
        )
    }

    /// The progress bar of the batch; `Some` while the wizard is minimized.
    pub fn batch_bar(&self) -> Option<BatchBarView> {
        present::batch::BatchPresenter::batch_bar(&self.session, &self.shell)
    }

    /// What the drag ghost and the target header show while `dragged` is
    /// over `target` (Browser AC 7): the selection moves when it holds the
    /// dragged tile, else the tile alone.
    pub fn drag_preview(&self, dragged: ItemId, target: GroupId) -> DragPreview {
        let library = self.session.library();
        let selected = library.selected_items();
        let items = if selected.contains(&dragged) {
            selected.to_vec()
        } else {
            vec![dragged]
        };
        let group = library.group(target);
        let name = group.map_or("", |g| g.name.as_str());
        DragPreview {
            allowed: group.is_some_and(|g| !g.locked),
            count: items.len(),
            caption: BrowserText::drag_caption(items.len(), name),
            drop_hint: BrowserText::drop_hint(items.len(), name),
            images: items.into_iter().take(3).collect(),
        }
    }

    /// The decoded preview of `item`, once it is ready.
    pub fn thumbnail(&self, item: ItemId) -> Option<Thumbnail> {
        match &self.session.library().item(item)?.state {
            ItemState::Ready(pixels) => Some(Thumbnail {
                width: pixels.width,
                height: pixels.height,
                rgba: Arc::from(pixels.data.as_slice()),
            }),
            _ => None,
        }
    }

    /// The stacking wizard; `None` while it is closed.
    pub fn wizard(&self) -> Option<WizardView> {
        present::wizard::WizardPresenter::wizard(&self.session, &self.shell, self.home.as_deref())
    }

    /// The Preferences modal (empty for now, AD-016).
    pub fn preferences(&self) -> PreferencesView {
        present::dialogs::DialogPresenter::preferences()
    }

    /// The question waiting for `Command::Confirm` or `Command::Dismiss`.
    pub fn confirmation(&self) -> Option<Confirmation> {
        self.shell.confirmation.clone()
    }

    fn edit(&mut self, op: EditOp) -> Result<Outcome, ApiError> {
        self.session.edit(op)?;
        Ok(Outcome::Done)
    }

    /// Tiles of a locked group cannot be selected.
    fn check_item_unlocked(&self, item: ItemId) -> Result<(), ApiError> {
        let library = self.session.library();
        let it = library.item(item).ok_or(ApiError::UnknownItem(item))?;
        match it.group.and_then(|g| library.group(g)) {
            Some(g) if g.locked => Err(ApiError::GroupLocked(g.id)),
            _ => Ok(()),
        }
    }
}

#[cfg(feature = "testkit")]
impl Stacker {
    /// Where frame files come from (tests observe which frames are decoded).
    pub fn set_frame_source(&mut self, factory: crate::testkit::FrameSourceFactory) {
        self.session.set_source_factory(factory);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wizard_tests;
