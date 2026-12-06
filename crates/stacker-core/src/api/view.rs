//! View-data: plain, owned snapshots of what the screens show (API-01).
//! Nothing here borrows from the session or names a worker type.

use super::{GroupId, ItemId};

/// The colour theme of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    /// The dark theme.
    Dark,
    /// The light theme.
    Light,
}

/// The alignment mode the user picks on the Method step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformChoice {
    /// The core picks the simplest model that explains the matches.
    Auto,
    /// Move the frames only; no scale or rotation.
    Reposition,
    /// One scale and a translation.
    ScaleTranslation,
    /// Scale, rotation and translation.
    Similarity,
    /// A full perspective transform.
    Perspective,
}

/// The fusion method the user picks on the Method step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusionChoice {
    /// Fuse by the depth map.
    DepthMap,
    /// Fuse by the Laplacian pyramid.
    Pyramid,
}

/// A setting of a fusion method that a slider or a segmented control edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterKey {
    /// The smoothing radius of the depth map.
    SmoothingRadius,
    /// The width of the blend between neighbouring frames in the depth map.
    TransitionWidth,
    /// The Laplacian levels of the pyramid.
    PyramidLevels,
    /// The side of the activity window of the pyramid.
    ActivityWindow,
}

/// A quick action on the frames of one group (decodable frames only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramesOperation {
    /// Switch every frame on.
    AllOn,
    /// Switch every frame off.
    AllOff,
    /// Flip every frame.
    Invert,
}

/// Which command a confirmation holds back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmKind {
    /// Group Automatically, which would replace the manual edits.
    Regroup,
    /// Opening another folder, which would cancel the running batch.
    LeaveDuringBatch,
}

/// A question the user must answer before a command goes ahead.
#[derive(Clone, Debug, PartialEq)]
pub struct Confirmation {
    /// The command the answer resumes.
    pub kind: ConfirmKind,
    /// The heading of the dialog.
    pub title: String,
    /// The text of the dialog.
    pub body: String,
    /// The label of the button that keeps things as they are.
    pub cancel_label: String,
    /// The label of the button that goes ahead.
    pub confirm_label: String,
    /// Whether going ahead loses something, so the dialog warns.
    pub destructive: bool,
}

/// The colour role of a chip, message or bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// The ordinary colour.
    Neutral,
    /// A quiet colour for what is not active.
    Muted,
    /// The accent colour.
    Accent,
    /// The colour of success.
    Success,
    /// The colour of a warning.
    Warning,
    /// The colour of an error.
    Danger,
}
/// How strongly a button stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    /// The main action.
    Primary,
    /// An ordinary action.
    Normal,
    /// An action that loses something.
    Destructive,
}
/// A button or link: its text, whether it works and an optional tooltip.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionView {
    /// The text.
    pub label: String,
    /// Whether the action can be used now.
    pub enabled: bool,
    /// The tooltip, such as the reason the action is disabled.
    pub tooltip: Option<String>,
}
/// A small label with a tone.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipView {
    /// The text.
    pub label: String,
    /// The colour role.
    pub tone: Tone,
}
/// A labelled progress bar.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressView {
    /// What is in progress.
    pub label: String,
    /// The progress as text, such as `14 / 32` or a percentage.
    pub value_text: String,
    /// The progress from 0.0 to 1.0.
    pub fraction: f32,
}
/// A decoded preview of one photo.
#[derive(Clone, Debug, PartialEq)]
pub struct Thumbnail {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The pixels, four bytes each in the order red, green, blue, alpha.
    pub rgba: std::sync::Arc<[u8]>,
}

// ---- Browser ----
/// What the browser window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserView {
    /// The toolbar above the content.
    pub toolbar: ToolbarView,
    /// The error banner of a failed navigation (U15).
    pub alert: Option<AlertView>, // U15
    /// The card shown while previews load or grouping runs.
    pub callout: Option<CalloutView>, // loading or grouping card
    /// The subfolders of the open folder.
    pub folders: Vec<FolderTileView>,
    /// The empty state, when the folder has no photos.
    pub empty: Option<EmptyView>,
    /// The groups in order, then the ungrouped photos.
    pub sections: Vec<SectionView>, // groups in order, then Ungrouped
    /// The selection bar; `None` while a dialog or the wizard shows.
    pub selection: Option<SelectionView>, // None while a dialog or the wizard shows
    /// The status bar.
    pub status: StatusView,
}
/// The toolbar of the browser.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarView {
    /// The path of the open folder, one crumb per folder.
    pub crumbs: Vec<CrumbView>,
    /// The button that opens the parent folder.
    pub up: ActionView,
    /// The label of the button that picks a folder.
    pub open_folder_label: String,
    /// The Group Automatically button.
    pub group_button: GroupButtonView,
    /// The Focus stacking button; `None` while no group is selected.
    pub stack_action: Option<StackActionView>,
    /// The label of the Preferences button.
    pub preferences_label: String,
}
/// One folder of the path in the toolbar.
#[derive(Clone, Debug, PartialEq)]
pub struct CrumbView {
    /// The folder name.
    pub label: String,
    /// The full path of the folder.
    pub path: std::path::PathBuf,
    /// Whether this is the open folder.
    pub current: bool,
}
/// The Group Automatically button: idle or running.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupButtonView {
    /// Ready to start grouping.
    Idle {
        /// The text of the button.
        label: String,
        /// Whether the button is the primary action, which it is while no group exists.
        emphasized: bool,
    },
    /// Grouping is running.
    Running {
        /// The text of the button.
        label: String,
        /// The progress as text, such as a percentage.
        value_text: String,
        /// The progress as a fraction from 0.0 to 1.0.
        fraction: f32,
    }, // "Grouping…", "46%"
}
/// The Focus stacking button.
#[derive(Clone, Debug, PartialEq)]
pub struct StackActionView {
    /// The text of the button.
    pub label: String,
    /// How many groups are selected.
    pub count: usize,
    /// The text of the action that unchecks every group.
    pub uncheck_label: String,
} // "Focus stacking", 3, "Uncheck all"
/// An error banner.
#[derive(Clone, Debug, PartialEq)]
pub struct AlertView {
    /// The heading.
    pub title: String,
    /// The text under the heading.
    pub message: String,
}
/// A card above the photos.
#[derive(Clone, Debug, PartialEq)]
pub enum CalloutView {
    /// A card that only informs.
    Information {
        /// The heading of the callout.
        title: String,
        /// The text under the heading.
        body: String,
    },
    /// A card with a progress bar and a button to stop the run.
    Progress {
        /// The heading of the callout.
        title: String,
        /// The text under the heading.
        body: String,
        /// The progress as text, such as a percentage.
        value_text: String,
        /// The progress as a fraction from 0.0 to 1.0.
        fraction: f32,
        /// The label of the button that stops the run.
        stop_label: String,
    },
}
/// A subfolder of the open folder.
#[derive(Clone, Debug, PartialEq)]
pub struct FolderTileView {
    /// The folder name.
    pub name: String,
    /// The photo count line shown under the folder name.
    pub details: String,
}
/// The empty state of a folder with no photos.
#[derive(Clone, Debug, PartialEq)]
pub struct EmptyView {
    /// The heading.
    pub title: String,
    /// The text under the heading.
    pub body: String,
    /// The label of the button that picks a folder.
    pub action_label: String,
}
/// Which section of the browser a view stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum SectionKey {
    /// A group.
    Group(GroupId),
    /// The photos that belong to no group.
    Ungrouped,
}
/// One group, or the ungrouped photos, with its header and tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionView {
    /// The group the section stands for, or the Ungrouped section.
    pub key: SectionKey,
    /// The heading.
    pub title: String,
    /// How many frames the section holds, as text.
    pub count_text: String,
    /// The file names of the group's first and last members, such as `a.cr3 – c.cr3`; `None` for
    /// the Ungrouped section.
    pub range_text: Option<String>,
    /// The check box that selects the group for stacking.
    pub check: Option<CheckView>,
    /// The status chip of the group.
    pub chip: Option<ChipView>,
    /// The note shown while the group is locked.
    pub lock_note: Option<String>, // "Locked while stacking"
    /// The button that shows the stacked file of the group.
    pub reveal: Option<ActionView>, // "Show IMG_9712_stack.tif"
    /// The button that deletes the group.
    pub delete: Option<ActionView>, // tooltip per Browser AC 12 / 23
    /// The progress of the previews that still load.
    pub loading: Option<ProgressView>, // "Loading previews", "21 / 93"
    /// Whether dragged photos can be dropped on the section.
    pub accepts_drop: bool,
    /// The photos of the section.
    pub tiles: Vec<TileView>,
}
/// A check box.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckView {
    /// Whether it is checked.
    pub checked: bool,
    /// Whether it can be changed.
    pub enabled: bool,
    /// The text for assistive technology and the tooltip.
    pub label: String,
}
/// One photo in a section.
#[derive(Clone, Debug, PartialEq)]
pub struct TileView {
    /// The photo.
    pub item: ItemId,
    /// The file name.
    pub name: String,
    /// Whether the preview is loading, ready or failed.
    pub state: TileState,
    /// Whether the photo is selected.
    pub selected: bool,
    /// Whether the tile reacts to clicks and drags; a locked group's tiles do not.
    pub interactive: bool,
    /// The text for assistive technology.
    pub accessible_label: String,
}
/// Where a tile's preview stands.
#[derive(Clone, Debug, PartialEq)]
pub enum TileState {
    /// The preview is not ready yet.
    Loading,
    /// The preview is ready; `Stacker::thumbnail` returns it.
    Ready,
    /// The file could not be decoded.
    Error {
        /// The short label on the tile.
        badge: String,
        /// The heading, which names the file that could not be decoded.
        title: String,
        /// Why the file could not be decoded.
        message: String,
    },
}
/// The bar that shows when photos are selected.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionView {
    /// The selection as text.
    pub text: String,
    /// The button that makes a group of the selection.
    pub new_group: ActionView,
    /// The button that takes the selection out of its groups.
    pub remove: ActionView,
    /// The button that clears the selection.
    pub clear: ActionView,
}
/// The status bar of the browser.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusView {
    /// The summary of the folder as text.
    pub summary: String,
    /// The selection as text, when something is selected.
    pub selection: Option<String>,
    /// The label of the thumbnail slider.
    pub thumbnails_label: String,
    /// The thumbnail width in pixels.
    pub thumbnail_size: u32,
    /// The smallest thumbnail size the slider allows, in pixels.
    pub thumbnail_minimum: u32,
    /// The largest thumbnail size the slider allows, in pixels.
    pub thumbnail_maximum: u32,
    /// The step of the slider in pixels.
    pub thumbnail_step: u32,
}
/// What the drag layer shows while photos are dragged over a group.
#[derive(Clone, Debug, PartialEq)]
pub struct DragPreview {
    /// Whether the group takes the drop.
    pub allowed: bool,
    /// How many photos move.
    pub count: usize,
    /// The photos shown in the ghost, at most three.
    pub images: Vec<ItemId>,
    /// The caption of the ghost.
    pub caption: String,
    /// The hint shown on the target group.
    pub drop_hint: String,
}
/// The progress bar of a running batch while the wizard is minimized.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchBarView {
    /// The heading.
    pub title: String,
    /// What the batch is doing, as text.
    pub detail: String,
    /// The overall progress from 0.0 to 1.0.
    pub fraction: f32,
    /// How many groups are done, as text.
    pub done_text: String,
    /// Whether the batch is still running.
    pub running: bool,
    /// The button that shows the wizard again.
    pub show: ActionView,
    /// The button that cancels the batch, while it runs.
    pub cancel: Option<ActionView>,
}
/// The Preferences modal.
#[derive(Clone, Debug, PartialEq)]
pub struct PreferencesView {
    /// The heading.
    pub title: String,
    /// The Close button.
    pub close: ActionView,
} // empty for now (AD-016); settings are added as fields later

// ---- Wizard ----
/// The stacking wizard modal.
#[derive(Clone, Debug, PartialEq)]
pub struct WizardView {
    /// The heading.
    pub title: String,
    /// The line under the heading.
    pub subtitle: String,
    /// The step indicator.
    pub steps: Vec<StepView>,
    /// The current step.
    pub step: WizardStep,
    /// Whether the wizard is hidden behind the batch bar.
    pub minimized: bool,
    /// The Close or Minimize button of the header.
    pub header_action: HeaderAction,
    /// The content of the current step.
    pub body: WizardBody,
    /// The message and the buttons of the footer.
    pub footer: FooterView,
}
/// A step of the wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    /// Choosing the frames of each group.
    Frames,
    /// Choosing the alignment and the fusion.
    Method,
    /// The batch runs and its results are shown.
    Processing,
}
/// Where a step stands in the indicator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// The step is behind.
    Done,
    /// The wizard is on this step.
    Current,
    /// The step is ahead.
    Upcoming,
}
/// One step of the indicator.
#[derive(Clone, Debug, PartialEq)]
pub struct StepView {
    /// The step number, from 1.
    pub number: u8,
    /// The name of the step.
    pub label: String,
    /// Where the step stands.
    pub state: StepState,
}
/// The button in the wizard header.
#[derive(Clone, Debug, PartialEq)]
pub enum HeaderAction {
    /// Closes the wizard.
    Close(ActionView),
    /// Hides the wizard behind the batch bar.
    Minimize(ActionView),
}
/// The content of the current wizard step.
#[derive(Clone, Debug, PartialEq)]
pub enum WizardBody {
    /// The Frames step.
    Frames(FramesView),
    /// The Method step.
    Method(MethodView),
    /// The Processing step.
    Processing(ProcessingView),
}
/// The footer of the wizard.
#[derive(Clone, Debug, PartialEq)]
pub struct FooterView {
    /// The message on the left, if any.
    pub message: Option<MessageView>,
    /// The buttons, left to right.
    pub buttons: Vec<FooterButton>,
}
/// What a footer message is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    /// Information.
    Information,
    /// Work is going on.
    Busy,
    /// A warning.
    Warning,
    /// An error.
    Error,
}
/// A message with a tone.
#[derive(Clone, Debug, PartialEq)]
pub struct MessageView {
    /// The text.
    pub text: String,
    /// The colour role.
    pub tone: Tone,
    /// What the message is about.
    pub kind: MessageKind,
}
/// What a footer button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FooterAction {
    /// Goes back one step.
    Back,
    /// Goes to the next step.
    Next,
    /// Starts the batch.
    Start,
    /// Hides the wizard behind the batch bar.
    Minimize,
    /// Cancels the batch.
    Cancel,
    /// Opens the folder of the stacked files.
    OpenOutputFolder,
    /// Closes the wizard.
    Close,
}
/// A button of the wizard footer.
#[derive(Clone, Debug, PartialEq)]
pub struct FooterButton {
    /// What it does.
    pub action: FooterAction,
    /// The text.
    pub label: String,
    /// Whether it can be used now.
    pub enabled: bool,
    /// How strongly it stands out.
    pub emphasis: Emphasis,
}

/// The Frames step.
#[derive(Clone, Debug, PartialEq)]
pub struct FramesView {
    /// The sentence above the frame groups.
    pub introduction: String,
    /// One entry per group of the batch.
    pub groups: Vec<FrameGroupView>,
}
/// One group on the Frames step.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameGroupView {
    /// The group.
    pub group: GroupId,
    /// The heading.
    pub title: String,
    /// How many frames are on, as text.
    pub summary: String,
    /// Why the group cannot be stacked, if it cannot.
    pub error: Option<String>,
    /// The buttons that switch all frames on or off or invert them.
    pub quick_actions: Vec<ActionView>, /* "All on", "All off", "Invert" */
    /// The frames of the group.
    pub frames: Vec<FrameCardView>,
}
/// One frame of a group on the Frames step.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameCardView {
    /// The photo.
    pub item: ItemId,
    /// The position of the frame in the group, as text.
    pub index_label: String,
    /// The file name.
    pub name: String,
    /// Whether the frame goes into the stack.
    pub on: bool,
    /// The badge `Can't decode` when the file cannot be decoded; `None` otherwise.
    pub broken: Option<String>,
    /// Whether the switch can be changed.
    pub enabled: bool,
    /// The text for assistive technology.
    pub accessible_label: String,
}
/// One option of a group of choices.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceView<K> {
    /// The value the option stands for.
    pub key: K,
    /// The text.
    pub label: String,
    /// The text under the label.
    pub description: String,
    /// The marker shown when the option is the default.
    pub default_label: Option<String>,
    /// Whether the option is the chosen one.
    pub selected: bool,
}
/// A group of choices, one of them chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceGroupView<K> {
    /// The heading.
    pub title: String,
    /// The text under the heading.
    pub description: String,
    /// The options.
    pub options: Vec<ChoiceView<K>>,
}
/// One segment of a segmented control.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentView {
    /// The text.
    pub label: String,
    /// The value the segment sets.
    pub value: f64,
    /// Whether the segment is the chosen one.
    pub selected: bool,
}
/// A control for one setting of the fusion method.
#[derive(Clone, Debug, PartialEq)]
pub enum ParameterView {
    /// A slider over a range of values.
    Slider {
        /// The setting the slider edits, as `Command::SetParameter` names it.
        key: ParameterKey,
        /// The name shown beside the slider.
        label: String,
        /// The current value.
        value: f64,
        /// The lowest value.
        minimum: f64,
        /// The highest value.
        maximum: f64,
        /// The distance between two values the slider can take.
        step: f64,
        /// The current value with its unit, as text.
        value_text: String,
        /// The lowest value with its unit, as text.
        minimum_text: String,
        /// The highest value with its unit, as text.
        maximum_text: String,
        /// The help text of the setting.
        help: String,
        /// Whether the value differs from the default.
        modified: bool,
    },
    /// A choice among a few values.
    Segmented {
        /// The setting the control edits, as `Command::SetParameter` names it.
        key: ParameterKey,
        /// The name shown beside the control.
        label: String,
        /// The choices, one of them selected.
        options: Vec<SegmentView>,
        /// The help text of the setting.
        help: String,
        /// Whether the value differs from the default.
        modified: bool,
    },
}
/// The Method step.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodView {
    /// The sentence above the method controls.
    pub introduction: String,
    /// The button that sets the parameters back to their defaults.
    pub reset: ActionView,
    /// The choice of the alignment mode.
    pub alignment: ChoiceGroupView<TransformChoice>,
    /// The choice of the fusion method.
    pub fusion: ChoiceGroupView<FusionChoice>,
    /// The controls of the chosen fusion method.
    pub parameters: Vec<ParameterView>,
}

/// The Processing step.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessingView {
    /// The heading, such as `Stacking 3 groups`, `Batch finished` or `Batch cancelled`.
    pub heading: String, // "Stacking 3 groups" / "Batch finished" / "Batch cancelled"
    /// The state of the batch as text, such as how many groups are done.
    pub summary: String, // "1 of 3 done · Group 2 checking frames", "2 stacked · 1 failed · re-fusing Group 1"
    /// The folder the stacked images are written to, as shown to the user.
    pub output_directory: String,
    /// The overall progress from 0.0 to 1.0.
    pub fraction: f32,
    /// The colour role of the progress bar.
    pub tone: Tone,
    /// One row per group.
    pub rows: Vec<RunRowView>,
}
/// One group of the batch on the Processing step.
#[derive(Clone, Debug, PartialEq)]
pub struct RunRowView {
    /// The group.
    pub group: GroupId,
    /// The heading.
    pub title: String,
    /// How many frames went in or were fused, as text.
    pub frames_text: String, // "31 frames in" / "21 of 23 fused"
    /// The photo shown beside the row.
    pub thumbnail: Option<ItemId>,
    /// Whether the row is drawn quieter: the group is queued, failed or was cancelled.
    pub dimmed: bool,
    /// The state of the group as a chip.
    pub chip: ChipView,
    /// The phases Align, Check frames and Fuse, each with its state.
    pub phases: Vec<PhaseView>, // Align (or "Align · reused"), Check frames, Fuse
    /// What the row says about the current state of the group.
    pub detail: RunDetail,
    /// The counts of the frame check, when there are any.
    pub check_summary: Option<CheckSummaryView>,
    /// The button that shows the stacked file, once there is one.
    pub reveal: Option<ActionView>,
    /// The panel of the frames left out, once the group is done.
    pub left_out: Option<LeftOutView>,
}
/// Where a phase of a group stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseState {
    /// The phase has not started.
    Pending,
    /// The phase is running.
    Current,
    /// The phase finished.
    Done,
    /// The phase failed.
    Failed,
}
/// One phase of a group.
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseView {
    /// The name of the phase.
    pub label: String,
    /// Where the phase stands.
    pub state: PhaseState,
}
/// The counts of the frame check.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckSummaryView {
    /// "Frame check:" before the counts on a running row; none in the disclosure.
    pub label: Option<String>,
    /// How many frames were excluded, as text.
    pub excluded_text: String,
    /// How many frames are suspect, as text.
    pub suspect_text: String,
} // "2 excluded", "1 suspect"
/// What a run row says under its phases.
#[derive(Clone, Debug, PartialEq)]
pub enum RunDetail {
    /// A message.
    Text {
        /// The message to show.
        text: String,
        /// How the message is coloured.
        tone: Tone,
    }, // "Waiting for Group 2", "Cancelled. Nothing was written."
    /// A progress bar.
    Progress(ProgressView), // "Aligning frames" "14 / 32"; "Checking frames for outliers" "14 / 31"; "Fusing with the depth map" "62%"; "Re-fusing with the saved alignment" "40%"
    /// The file that was written.
    Output {
        /// The path of the written file, relative to the folder.
        path_text: String,
    }, // "stacked/<stem>_stack.tif" (AD-011)
    /// The reason the group failed.
    Failure {
        /// Why the group failed.
        reason: String,
    },
}
/// The panel of the frames that processing left out or flagged, where the user can put them back.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOutView {
    /// The text of the disclosure header.
    pub label: String,
    /// Whether the panel is open.
    pub expanded: bool, // "Frames left out"
    /// The counts of excluded and suspect frames.
    pub summary: CheckSummaryView,
    /// The frames, one row each.
    pub rows: Vec<LeftOutRowView>,
    /// The note under the rows about fusing again.
    pub note: String, // "Changes ready. Re-fuse reuses this group’s alignment…"
    /// The button that fuses the group again; it works only when a switch differs.
    pub refuse: ActionView, // "Re-fuse group" / "Re-fusing…", enabled only when a switch differs
}
/// One frame of the left-out panel.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOutRowView {
    /// The photo.
    pub item: ItemId,
    /// The file name.
    pub name: String,
    /// The position of the frame in the group, as text.
    pub index_label: String, // "Frame #18"
    /// Whether the frame was excluded or is suspect.
    pub badge: ChipView, // "Excluded" (danger) / "Suspect" (warning)
    /// Why the frame was flagged, in plain words.
    pub reason: String,
    /// The warning shown when a flagged frame is used in the fusion.
    pub warning: Option<String>, // "Used in the fusion. Check this area in the result."
    /// The measurements that decided, as text (AD-014).
    pub metrics_text: String, // "scene match 0.41 · local motion 7.2% of area" (AD-014)
    /// Whether the frame takes part in the next fuse.
    pub used: bool,
    /// Whether the switch differs from how the finished run treated the frame.
    pub changed: bool,
    /// Whether the switch can be changed.
    pub enabled: bool,
    /// The text of the switch, `Used` or `Left out`.
    pub toggle_label: String, // "Used" / "Left out"
    /// The text for assistive technology.
    pub accessible_label: String,
}
