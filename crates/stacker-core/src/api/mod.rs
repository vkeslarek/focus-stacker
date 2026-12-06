//! `stacker_core::api` - the only surface the UI uses. Commands go in, owned
//! view-data and change notifications come out; no worker type escapes.

mod browser_commands;
mod present;
mod shell;
pub mod view;
mod wizard_commands;

use crate::library::{EditError, EditOperation, ItemState};
use crate::session::{GroupOutcome, NavigationOutcome, Session};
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
    /// The LibRaw version.
    pub libraw: String,
    /// The libvips version.
    pub libvips: String,
    /// The OpenCV version.
    pub opencv: String,
}

impl LibraryVersions {
    /// Reads the versions from the loaded libraries, not from the headers.
    pub fn current() -> LibraryVersions {
        LibraryVersions {
            libraw: crate::ffi::libraw::LibRaw::version(),
            libvips: crate::ffi::vips::Vips::version(),
            opencv: crate::image::OpenCv::version(),
        }
    }
}

/// Called from worker threads when `Stacker::pump` has work.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The facade the UI talks to: it takes commands and hands out owned view-data. It owns the
/// session, the shell state and the revision counter.
pub struct Stacker {
    session: Session,
    shell: Shell,
    /// The home directory, shown as `~` (U14).
    home: Option<PathBuf>,
    revision: u64,
}

/// Something the user asked for. The UI sends it to `Stacker::execute`.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    // Navigation (guarded: a running batch yields NeedsConfirmation(LeaveDuringBatch))
    /// Opens the folder at the path.
    OpenFolder(PathBuf),
    /// Opens the parent of the open folder.
    OpenParent,
    /// Opens the subfolder of the open folder with this name.
    OpenSubfolder(String),
    // Grouping
    /// Starts automatic grouping, or asks first when the groups were edited by hand.
    GroupAutomatically,
    /// Stops the running grouping; refused when none runs.
    StopGrouping,
    // The pending confirmation
    /// Answers the waiting question with yes.
    Confirm,
    /// Answers the waiting question with no.
    Dismiss,
    // Selection and editing
    /// Changes the selection of items.
    SelectItem {
        /// The item the selection change applies to.
        item: ItemId,
        /// How the change combines with the current selection.
        mode: SelectMode,
    },
    /// Deselects every item.
    ClearSelection,
    /// Checks or unchecks a group for stacking.
    SetGroupChecked {
        /// The group whose check box changed.
        group: GroupId,
        /// Whether the group is now checked for stacking.
        checked: bool,
    },
    /// Unchecks every group checked for stacking.
    UncheckAllGroups,
    /// Makes a group of the selected items.
    NewGroupFromSelection,
    /// Takes the selected items out of their groups.
    RemoveSelectionFromGroup,
    /// Moves the selection when `dragged` is selected.
    DropOnGroup {
        /// The item the user dragged.
        dragged: ItemId,
        /// The group the item was dropped on.
        group: GroupId,
    },
    /// Deletes a group; its items become ungrouped.
    DeleteGroup(GroupId),
    /// Asks to show the stacked file of the group in the file manager.
    RevealGroupOutput(GroupId),
    // Preferences (session only)
    /// Sets the thumbnail width in pixels.
    SetThumbnailSize(u32),
    /// Sets the colour theme.
    SetTheme(ThemeChoice),
    // Wizard
    /// Opens the stacking wizard for the selected groups.
    OpenWizard,
    /// Closes the wizard.
    CloseWizard,
    /// Hides the wizard and shows its batch bar.
    MinimizeWizard,
    /// Shows the minimized wizard again.
    RestoreWizard,
    /// Switches one frame of a group on or off in the wizard.
    SetFrameOn {
        /// The group the frame belongs to.
        group: GroupId,
        /// The frame to switch.
        item: ItemId,
        /// Whether the frame takes part in the stack.
        on: bool,
    },
    /// Goes to the next wizard step.
    Next,
    /// Goes back one wizard step.
    Back,
    /// Sets the transform mode of the alignment.
    SetTransform(TransformChoice),
    /// Sets the fusion method.
    SetFusion(FusionChoice),
    /// Clamped to the core range, snapped to its step.
    SetParameter {
        /// The setting to change.
        key: ParameterKey,
        /// The new value of the setting.
        value: f64,
    },
    /// Sets the parameters of the fusion methods back to their defaults.
    ResetParameters,
    /// Starts the batch for the frames toggled on.
    StartStacking,
    /// Cancels the running batch.
    CancelBatch,
    /// Applies a quick action to the frames of a group.
    SetGroupFrames {
        /// The group whose frames the action applies to.
        group: GroupId,
        /// The quick action to apply to the frames of the group.
        operation: FramesOperation,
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
    /// Fuses the group again from its kept alignment, with the excluded frames the user put back.
    Refuse(GroupId),
    /// Asks to show the stacked file of the group in the file manager.
    RevealOutput(GroupId),
    /// Asks to open the `stacked` folder of the open folder.
    OpenOutputFolder,
}

/// What a command that was accepted led to.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The command is done.
    Done,
    /// The command waits for the user's answer to this question: `Confirm` carries it out,
    /// `Dismiss` drops it.
    NeedsConfirmation(Confirmation),
    /// The UI has to run this platform action.
    Effect(Effect),
}

/// A platform action the UI runs; the core never calls the platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Show the path in the file manager.
    RevealPath(PathBuf),
    /// Open the path with the system.
    OpenPath(PathBuf),
}

/// Why the facade refused a command. The message is the `Display` text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    /// No folder is open.
    NoFolder,
    /// The folder cannot be read; the message says why.
    FolderUnreadable(String),
    /// No group is selected.
    NoGroupSelected,
    /// The wizard is already open.
    WizardOpen,
    /// The wizard is not open.
    NoWizard,
    /// The batch is still running.
    BatchRunning,
    /// The action does not exist on this wizard step.
    WrongStep,
    /// The action is blocked; the message says why.
    Blocked(String),
    /// The group is locked while it is stacked.
    GroupLocked(GroupId),
    /// The file cannot be decoded, so it cannot be grouped.
    ItemNotDecodable(ItemId),
    /// The photo is not in the open folder.
    UnknownItem(ItemId),
    /// The group does not exist.
    UnknownGroup(GroupId),
    /// No question is waiting for an answer.
    NoConfirmation,
    /// The group has no change to fuse again.
    NothingToRefuse(GroupId),
    /// The group has no stacked file yet.
    NoOutput(GroupId),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::NoFolder => write!(formatter, "No folder is open."),
            ApiError::FolderUnreadable(message) => {
                write!(formatter, "The folder cannot be read: {m}.", m = message)
            }
            ApiError::NoGroupSelected => write!(formatter, "No group is selected."),
            ApiError::WizardOpen => write!(formatter, "The stacking wizard is already open."),
            ApiError::NoWizard => write!(formatter, "The stacking wizard is not open."),
            ApiError::BatchRunning => write!(formatter, "The stacking batch is still running."),
            ApiError::WrongStep => write!(formatter, "That is not possible on this wizard step."),
            ApiError::Blocked(message) => write!(formatter, "{m}.", m = message),
            ApiError::GroupLocked(_) => {
                write!(formatter, "The group is locked while it is stacked.")
            }
            ApiError::ItemNotDecodable(_) => {
                write!(
                    formatter,
                    "A file that cannot be decoded cannot be grouped."
                )
            }
            ApiError::UnknownItem(_) => write!(formatter, "That photo is not in this folder."),
            ApiError::UnknownGroup(_) => write!(formatter, "That group no longer exists."),
            ApiError::NoConfirmation => write!(formatter, "Nothing is waiting for an answer."),
            ApiError::NothingToRefuse(_) => {
                write!(formatter, "The group has no change to fuse again.")
            }
            ApiError::NoOutput(_) => write!(formatter, "The group has no stacked file yet."),
        }
    }
}

impl std::error::Error for ApiError {}

impl From<EditError> for ApiError {
    fn from(error: EditError) -> Self {
        match error {
            EditError::ItemNotDecodable(item) => ApiError::ItemNotDecodable(item),
            EditError::UnknownItem(item) => ApiError::UnknownItem(item),
            EditError::UnknownGroup(group) => ApiError::UnknownGroup(group),
            EditError::NoItems => ApiError::Blocked("No frames are selected".into()),
            EditError::GroupLocked(group) => ApiError::GroupLocked(group),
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

    /// Runs one command on the session or the shell; each arm is one method of the family the
    /// command belongs to (`browser_commands.rs`, `wizard_commands.rs`).
    fn run(&mut self, command: Command) -> Result<Outcome, ApiError> {
        match command {
            Command::OpenFolder(directory) => self.open_folder(&directory),
            Command::OpenParent => self.open_parent(),
            Command::OpenSubfolder(name) => self.open_subfolder(name),
            Command::SelectItem { item, mode } => self.select_item(item, mode),
            Command::ClearSelection => self.clear_selection(),
            Command::SetGroupChecked { group, checked } => self.set_group_checked(group, checked),
            Command::UncheckAllGroups => self.uncheck_all_groups(),
            Command::NewGroupFromSelection => self.new_group_from_selection(),
            Command::RemoveSelectionFromGroup => self.remove_selection_from_group(),
            Command::DropOnGroup { dragged, group } => self.drop_on_group(dragged, group),
            Command::DeleteGroup(group) => self.edit(EditOperation::DeleteGroup { group }),
            Command::GroupAutomatically => self.group_automatically(),
            Command::StopGrouping => self.stop_grouping(),
            Command::Confirm => self.confirm(),
            Command::Dismiss => self.dismiss(),
            Command::RevealGroupOutput(group) | Command::RevealOutput(group) => {
                self.reveal_output(group)
            }
            Command::OpenOutputFolder => self.open_output_folder(),
            Command::SetThumbnailSize(pixels) => self.set_thumbnail_size(pixels),
            Command::SetTheme(theme) => self.set_theme(theme),
            Command::OpenWizard => self.open_wizard(),
            Command::CloseWizard => self.close_wizard(),
            Command::MinimizeWizard => self.minimize_wizard(),
            Command::RestoreWizard => self.restore_wizard(),
            Command::SetFrameOn { group, item, on } => self.set_frame_on(group, item, on),
            Command::Next => self.next_step(),
            Command::Back => self.previous_step(),
            Command::SetTransform(choice) => self.set_transform(choice),
            Command::SetFusion(choice) => self.set_fusion(choice),
            Command::SetParameter { key, value } => self.set_parameter(key, value),
            Command::ResetParameters => self.reset_parameters(),
            Command::StartStacking => self.start_stacking(),
            Command::CancelBatch => self.cancel_batch(),
            Command::SetGroupFrames { group, operation } => self.set_group_frames(group, operation),
            Command::ToggleLeftOut(group) => self.toggle_left_out(group),
            Command::SetFrameUsed { group, item, used } => self.set_frame_used(group, item, used),
            Command::Refuse(group) => self.refuse_group(group),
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
        self.shell.outputs.retain(|id, output| {
            library
                .group(*id)
                .is_some_and(|group| group.members == output.members)
        });
    }

    /// Keeps the output of every group whose run is done.
    fn remember_outputs(&mut self) {
        let Some(batch) = self.session.wizard().and_then(|wizard| wizard.batch()) else {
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
        let name = group.map_or("", |target_group| target_group.name.as_str());
        DragPreview {
            allowed: group.is_some_and(|target_group| !target_group.locked),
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

    /// Applies a manual group edit to the session.
    fn edit(&mut self, operation: EditOperation) -> Result<Outcome, ApiError> {
        self.session.edit(operation)?;
        Ok(Outcome::Done)
    }

    /// Tiles of a locked group cannot be selected.
    fn check_item_unlocked(&self, item: ItemId) -> Result<(), ApiError> {
        let library = self.session.library();
        let found = library.item(item).ok_or(ApiError::UnknownItem(item))?;
        match found.group.and_then(|group| library.group(group)) {
            Some(group) if group.locked => Err(ApiError::GroupLocked(group.id)),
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
