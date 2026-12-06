//! View-data: plain, owned snapshots of what the screens show (API-01).
//! Nothing here borrows from the session or names a worker type.

use super::{GroupId, ItemId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformChoice {
    Auto,
    Reposition,
    ScaleTranslation,
    Similarity,
    Perspective,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusionChoice {
    DepthMap,
    Pyramid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterKey {
    SmoothingRadius,
    TransitionWidth,
    PyramidLevels,
    ActivityWindow,
}

/// A quick action on the frames of one group (decodable frames only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramesOperation {
    AllOn,
    AllOff,
    Invert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmKind {
    Regroup,
    LeaveDuringBatch,
}

/// A question the user must answer before a command goes ahead.
#[derive(Clone, Debug, PartialEq)]
pub struct Confirmation {
    pub kind: ConfirmKind,
    pub title: String,
    pub body: String,
    pub cancel_label: String,
    pub confirm_label: String,
    pub destructive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Muted,
    Accent,
    Success,
    Warning,
    Danger,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Primary,
    Normal,
    Destructive,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ActionView {
    pub label: String,
    pub enabled: bool,
    pub tooltip: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChipView {
    pub label: String,
    pub tone: Tone,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressView {
    pub label: String,
    pub value_text: String,
    pub fraction: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: std::sync::Arc<[u8]>,
}

// ---- Browser ----
#[derive(Clone, Debug, PartialEq)]
pub struct BrowserView {
    pub toolbar: ToolbarView,
    pub alert: Option<AlertView>,     // U15
    pub callout: Option<CalloutView>, // loading or grouping card
    pub folders: Vec<FolderTileView>,
    pub empty: Option<EmptyView>,
    pub sections: Vec<SectionView>, // groups in order, then Ungrouped
    pub selection: Option<SelectionView>, // None while a dialog or the wizard shows
    pub status: StatusView,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarView {
    pub crumbs: Vec<CrumbView>,
    pub up: ActionView,
    pub open_folder_label: String,
    pub group_button: GroupButtonView,
    pub stack_action: Option<StackActionView>,
    pub preferences_label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CrumbView {
    pub label: String,
    pub path: std::path::PathBuf,
    pub current: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum GroupButtonView {
    Idle {
        /// The text of the button.
        label: String,
        /// Whether the button is the primary action, which it is while no group exists.
        emphasized: bool,
    },
    Running {
        /// The text of the button.
        label: String,
        /// The progress as text, such as a percentage.
        value_text: String,
        /// The progress as a fraction from 0.0 to 1.0.
        fraction: f32,
    }, // "Grouping…", "46%"
}
#[derive(Clone, Debug, PartialEq)]
pub struct StackActionView {
    pub label: String,
    pub count: usize,
} // "Focus stacking", 3
#[derive(Clone, Debug, PartialEq)]
pub struct AlertView {
    pub title: String,
    pub message: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum CalloutView {
    Information {
        /// The heading of the callout.
        title: String,
        /// The text under the heading.
        body: String,
    },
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
#[derive(Clone, Debug, PartialEq)]
pub struct FolderTileView {
    pub name: String,
    /// The photo count line shown under the folder name.
    pub details: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct EmptyView {
    pub title: String,
    pub body: String,
    pub action_label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum SectionKey {
    Group(GroupId),
    Ungrouped,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SectionView {
    pub key: SectionKey,
    pub title: String,
    pub count_text: String,
    pub range_text: Option<String>,
    pub check: Option<CheckView>,
    pub chip: Option<ChipView>,
    pub lock_note: Option<String>,     // "Locked while stacking"
    pub reveal: Option<ActionView>,    // "Show IMG_9712_stack.tif"
    pub delete: Option<ActionView>,    // tooltip per Browser AC 12 / 23
    pub loading: Option<ProgressView>, // "Loading previews", "21 / 93"
    pub accepts_drop: bool,
    pub tiles: Vec<TileView>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CheckView {
    pub checked: bool,
    pub enabled: bool,
    pub label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct TileView {
    pub item: ItemId,
    pub name: String,
    pub state: TileState,
    pub selected: bool,
    pub interactive: bool,
    pub accessible_label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum TileState {
    Loading,
    Ready,
    Error {
        /// The short label on the tile.
        badge: String,
        /// The heading, which names the file that could not be decoded.
        title: String,
        /// Why the file could not be decoded.
        message: String,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionView {
    pub text: String,
    pub new_group: ActionView,
    pub remove: ActionView,
    pub clear: ActionView,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StatusView {
    pub summary: String,
    pub selection: Option<String>,
    pub thumbnails_label: String,
    pub thumbnail_size: u32,
    /// The smallest thumbnail size the slider allows, in pixels.
    pub thumbnail_minimum: u32,
    /// The largest thumbnail size the slider allows, in pixels.
    pub thumbnail_maximum: u32,
    pub thumbnail_step: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct DragPreview {
    pub allowed: bool,
    pub count: usize,
    pub images: Vec<ItemId>,
    pub caption: String,
    pub drop_hint: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct BatchBarView {
    pub title: String,
    pub detail: String,
    pub fraction: f32,
    pub done_text: String,
    pub running: bool,
    pub show: ActionView,
    pub cancel: Option<ActionView>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PreferencesView {
    pub title: String,
    pub close: ActionView,
} // empty for now (AD-016); settings are added as fields later

// ---- Wizard ----
#[derive(Clone, Debug, PartialEq)]
pub struct WizardView {
    pub title: String,
    pub subtitle: String,
    pub steps: Vec<StepView>,
    pub step: WizardStep,
    pub minimized: bool,
    pub header_action: HeaderAction,
    pub body: WizardBody,
    pub footer: FooterView,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    Frames,
    Method,
    Processing,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Upcoming,
}
#[derive(Clone, Debug, PartialEq)]
pub struct StepView {
    pub number: u8,
    pub label: String,
    pub state: StepState,
}
#[derive(Clone, Debug, PartialEq)]
pub enum HeaderAction {
    Close(ActionView),
    Minimize(ActionView),
}
#[derive(Clone, Debug, PartialEq)]
pub enum WizardBody {
    Frames(FramesView),
    Method(MethodView),
    Processing(ProcessingView),
}
#[derive(Clone, Debug, PartialEq)]
pub struct FooterView {
    pub message: Option<MessageView>,
    pub buttons: Vec<FooterButton>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    Information,
    Busy,
    Warning,
    Error,
}
#[derive(Clone, Debug, PartialEq)]
pub struct MessageView {
    pub text: String,
    pub tone: Tone,
    pub kind: MessageKind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FooterAction {
    Back,
    Next,
    Start,
    Minimize,
    Cancel,
    OpenOutputFolder,
    Close,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FooterButton {
    pub action: FooterAction,
    pub label: String,
    pub enabled: bool,
    pub emphasis: Emphasis,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FramesView {
    /// The sentence above the frame groups.
    pub introduction: String,
    pub groups: Vec<FrameGroupView>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FrameGroupView {
    pub group: GroupId,
    pub title: String,
    pub summary: String,
    pub error: Option<String>,
    pub quick_actions: Vec<ActionView>, /* "All on", "All off", "Invert" */
    pub frames: Vec<FrameCardView>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FrameCardView {
    pub item: ItemId,
    pub index_label: String,
    pub name: String,
    pub on: bool,
    pub broken: Option<String>, /* "Can't decode" */
    pub enabled: bool,
    pub accessible_label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceView<K> {
    pub key: K,
    pub label: String,
    pub description: String,
    pub default_label: Option<String>,
    pub selected: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceGroupView<K> {
    pub title: String,
    pub description: String,
    pub options: Vec<ChoiceView<K>>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentView {
    pub label: String,
    pub value: f64,
    pub selected: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum ParameterView {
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
#[derive(Clone, Debug, PartialEq)]
pub struct MethodView {
    /// The sentence above the method controls.
    pub introduction: String,
    pub reset: ActionView,
    pub alignment: ChoiceGroupView<TransformChoice>,
    pub fusion: ChoiceGroupView<FusionChoice>,
    /// The controls of the chosen fusion method.
    pub parameters: Vec<ParameterView>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessingView {
    pub heading: String, // "Stacking 3 groups" / "Batch finished" / "Batch cancelled"
    pub summary: String, // "1 of 3 done · Group 2 checking frames", "2 stacked · 1 failed · re-fusing Group 1"
    /// The folder the stacked images are written to, as shown to the user.
    pub output_directory: String,
    pub fraction: f32,
    pub tone: Tone,
    pub rows: Vec<RunRowView>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct RunRowView {
    pub group: GroupId,
    pub title: String,
    pub frames_text: String, // "31 frames in" / "21 of 23 fused"
    pub thumbnail: Option<ItemId>,
    pub dimmed: bool,
    pub chip: ChipView,
    pub phases: Vec<PhaseView>, // Align (or "Align · reused"), Check frames, Fuse
    pub detail: RunDetail,
    pub check_summary: Option<CheckSummaryView>,
    pub reveal: Option<ActionView>,
    pub left_out: Option<LeftOutView>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseState {
    Pending,
    Current,
    Done,
    Failed,
}
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseView {
    pub label: String,
    pub state: PhaseState,
}
#[derive(Clone, Debug, PartialEq)]
pub struct CheckSummaryView {
    /// "Frame check:" before the counts on a running row; none in the disclosure.
    pub label: Option<String>,
    pub excluded_text: String,
    pub suspect_text: String,
} // "2 excluded", "1 suspect"
#[derive(Clone, Debug, PartialEq)]
pub enum RunDetail {
    Text {
        /// The message to show.
        text: String,
        /// How the message is coloured.
        tone: Tone,
    }, // "Waiting for Group 2", "Cancelled. Nothing was written."
    Progress(ProgressView), // "Aligning frames" "14 / 32"; "Checking frames for outliers" "14 / 31"; "Fusing with the depth map" "62%"; "Re-fusing with the saved alignment" "40%"
    Output {
        /// The path of the written file, relative to the folder.
        path_text: String,
    }, // "stacked/<stem>_stack.tif" (AD-011)
    Failure {
        /// Why the group failed.
        reason: String,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOutView {
    pub label: String,
    pub expanded: bool, // "Frames left out"
    pub summary: CheckSummaryView,
    pub rows: Vec<LeftOutRowView>,
    pub note: String, // "Changes ready. Re-fuse reuses this group’s alignment…"
    pub refuse: ActionView, // "Re-fuse group" / "Re-fusing…", enabled only when a switch differs
}
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOutRowView {
    pub item: ItemId,
    pub name: String,
    pub index_label: String, // "Frame #18"
    pub badge: ChipView,     // "Excluded" (danger) / "Suspect" (warning)
    pub reason: String,
    pub warning: Option<String>, // "Used in the fusion. Check this area in the result."
    pub metrics_text: String,    // "scene match 0.41 · local motion 7.2% of area" (AD-014)
    pub used: bool,
    pub changed: bool,
    pub enabled: bool,
    pub toggle_label: String, // "Used" / "Left out"
    pub accessible_label: String,
}
