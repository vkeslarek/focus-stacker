# The core API facade

The public surface of `stacker_core::api`, kept in the repository so `crates/stacker-core/tests/api/api_surface.rs`
checks it in every checkout (the design's specs are local). Change an `api` item and this file in the same commit.

## Core API Facade (API-01..03)

Module `crates/stacker-core/src/api/`. Everything the UI may touch is in it; everything in it is plain data or the facade.

```rust
//! stacker_core::api - the only surface stacker-ui uses.

pub use crate::library::{GroupId, ItemId, SelectMode};   // plain Copy ids and a value enum
pub use view::*;                                          // the view-data below
pub use crate::platform::Os;                              // packaging: `Os::start_folder` gives the start folder per OS (PKG-05)

/// Versions of the native libraries that are loaded (`--version`, packaging PKG-40).
pub struct LibraryVersions { pub libraw: String, pub libvips: String, pub opencv: String }

impl LibraryVersions {
    /// Reads the versions from the loaded libraries, not from the headers.
    pub fn current() -> LibraryVersions;
}

/// Called from worker threads when `Stacker::pump` has work.
pub type Waker = std::sync::Arc<dyn Fn() + Send + Sync>;

pub struct Stacker { /* session: Session, shell: Shell, revision: u64 */ }

impl Stacker {
    pub fn new(waker: Waker) -> Stacker;
    /// Drains worker events; true when any view changed. Call on the UI thread.
    pub fn pump(&mut self) -> bool;
    /// Increments whenever any view may have changed (pump or execute).
    pub fn revision(&self) -> u64;
    pub fn execute(&mut self, command: Command) -> Result<Outcome, ApiError>;

    // Queries: owned snapshots, built on demand.
    pub fn browser(&self) -> BrowserView;
    pub fn wizard(&self) -> Option<WizardView>;          // None when no wizard exists
    pub fn batch_bar(&self) -> Option<BatchBarView>;     // Some while the wizard is minimized
    pub fn confirmation(&self) -> Option<Confirmation>;
    pub fn preferences(&self) -> PreferencesView;
    pub fn drag_preview(&self, dragged: ItemId, target: GroupId) -> DragPreview;
    pub fn thumbnail(&self, item: ItemId) -> Option<Thumbnail>;
}

#[cfg(feature = "testkit")]
impl Stacker {
    /// Where frame files come from (tests observe which frames are decoded).
    pub fn set_frame_source(&mut self, factory: crate::testkit::FrameSourceFactory);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    // Navigation (guarded: a running batch yields NeedsConfirmation(LeaveDuringBatch))
    OpenFolder(std::path::PathBuf), OpenParent, OpenSubfolder(String),
    // Grouping
    GroupAutomatically, StopGrouping,
    // The pending confirmation
    Confirm, Dismiss,
    // Selection and editing
    SelectItem { item: ItemId, mode: SelectMode }, ClearSelection,
    SetGroupChecked { group: GroupId, checked: bool },
    UncheckAllGroups,
    NewGroupFromSelection, RemoveSelectionFromGroup,
    DropOnGroup { dragged: ItemId, group: GroupId },   // moves the selection when `dragged` is selected
    DeleteGroup(GroupId), RevealGroupOutput(GroupId),
    // Preferences (session only)
    SetThumbnailSize(u32), SetTheme(ThemeChoice),
    // Wizard
    OpenWizard, CloseWizard, MinimizeWizard, RestoreWizard,
    SetFrameOn { group: GroupId, item: ItemId, on: bool },
    Next, Back,
    SetTransform(TransformChoice), SetFusion(FusionChoice),
    SetParameter { key: ParameterKey, value: f64 },   // clamped to the core range, snapped to its step
    ResetParameters,
    StartStacking, CancelBatch,
    SetGroupFrames { group: GroupId, operation: FramesOperation },          // All on / All off / Invert
    ToggleLeftOut(GroupId),                                   // the "Frames left out" disclosure
    SetFrameUsed { group: GroupId, item: ItemId, used: bool }, // excluded frames only (AD-010); wraps `set_reinclude`
    Refuse(GroupId),
    RevealOutput(GroupId), OpenOutputFolder,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome { Done, NeedsConfirmation(Confirmation), Effect(Effect) }

#[derive(Clone, Debug, PartialEq)]
pub enum Effect { RevealPath(std::path::PathBuf), OpenPath(std::path::PathBuf) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    NoFolder, FolderUnreadable(String), NoGroupSelected, WizardOpen, NoWizard,
    BatchRunning, WrongStep, Blocked(String), GroupLocked(GroupId),
    ItemNotDecodable(ItemId), UnknownItem(ItemId), UnknownGroup(GroupId),
    NoConfirmation, NothingToRefuse(GroupId), NoOutput(GroupId),
}
impl std::fmt::Display for ApiError { /* one English sentence each */ }
impl std::error::Error for ApiError {}
```

### View-data (`api::view`)

All `#[derive(Clone, Debug, PartialEq)]`, all fields `pub`, all owned. No `Arc<dyn …>`, no core state type.

```rust
pub enum Tone { Neutral, Muted, Accent, Success, Warning, Danger }
pub enum Emphasis { Primary, Normal, Destructive }
pub enum ThemeChoice { Dark, Light }

pub struct ActionView { pub label: String, pub enabled: bool, pub tooltip: Option<String> }
pub struct ChipView { pub label: String, pub tone: Tone }
pub struct ProgressView { pub label: String, pub value_text: String, pub fraction: f32 }
pub struct Thumbnail { pub width: u32, pub height: u32, pub rgba: std::sync::Arc<[u8]> }

// ---- Browser ----
pub struct BrowserView {
    pub toolbar: ToolbarView,
    pub alert: Option<AlertView>,              // U15
    pub callout: Option<CalloutView>,          // loading or grouping card
    pub folders: Vec<FolderTileView>,
    pub empty: Option<EmptyView>,
    pub sections: Vec<SectionView>,            // groups in order, then Ungrouped
    pub selection: Option<SelectionView>,      // None while a dialog or the wizard shows
    pub status: StatusView,
}
pub struct ToolbarView {
    pub crumbs: Vec<CrumbView>, pub up: ActionView, pub open_folder_label: String,
    pub group_button: GroupButtonView, pub stack_action: Option<StackActionView>,
    pub preferences_label: String,
}
pub struct CrumbView { pub label: String, pub path: std::path::PathBuf, pub current: bool }
pub enum GroupButtonView {
    Idle { label: String, emphasized: bool },                         // primary while nothing is grouped
    Running { label: String, value_text: String, fraction: f32 },     // "Grouping…", "46%"
}
pub struct StackActionView { pub label: String, pub count: usize, pub uncheck_label: String }    // "Focus stacking", 3, "Uncheck all"
pub struct AlertView { pub title: String, pub message: String }
pub enum CalloutView {
    Information { title: String, body: String },
    Progress { title: String, body: String, value_text: String, fraction: f32, stop_label: String },
}
pub struct FolderTileView { pub name: String, pub details: String }
pub struct EmptyView { pub title: String, pub body: String, pub action_label: String }
pub enum SectionKey { Group(GroupId), Ungrouped }
pub struct SectionView {
    pub key: SectionKey,
    pub title: String, pub count_text: String, pub range_text: Option<String>,
    pub check: Option<CheckView>,
    pub chip: Option<ChipView>,
    pub lock_note: Option<String>,             // "Locked while stacking"
    pub reveal: Option<ActionView>,            // "Show IMG_9712_stack.tif"
    pub delete: Option<ActionView>,            // tooltip per Browser AC 12 / 23
    pub loading: Option<ProgressView>,         // "Loading previews", "21 / 93"
    pub accepts_drop: bool,
    pub tiles: Vec<TileView>,
}
pub struct CheckView { pub checked: bool, pub enabled: bool, pub label: String }
pub struct TileView {
    pub item: ItemId, pub name: String, pub state: TileState,
    pub selected: bool, pub interactive: bool, pub accessible_label: String,
}
pub enum TileState { Loading, Ready, Error { badge: String, title: String, message: String } }
pub struct SelectionView { pub text: String, pub new_group: ActionView, pub remove: ActionView, pub clear: ActionView }
pub struct StatusView {
    pub summary: String, pub selection: Option<String>,
    pub thumbnails_label: String, pub thumbnail_size: u32, pub thumbnail_minimum: u32, pub thumbnail_maximum: u32, pub thumbnail_step: u32,
}
pub struct DragPreview { pub allowed: bool, pub count: usize, pub images: Vec<ItemId>, pub caption: String, pub drop_hint: String }
pub enum ConfirmKind { Regroup, LeaveDuringBatch }
pub struct Confirmation {
    pub kind: ConfirmKind, pub title: String, pub body: String,
    pub cancel_label: String, pub confirm_label: String, pub destructive: bool,
}
pub struct BatchBarView {
    pub title: String, pub detail: String, pub fraction: f32, pub done_text: String,
    pub running: bool, pub show: ActionView, pub cancel: Option<ActionView>,
}
pub struct PreferencesView { pub title: String, pub close: ActionView }   // empty for now (AD-016); settings are added as fields later

// ---- Wizard ----
pub struct WizardView {
    pub title: String, pub subtitle: String,
    pub steps: Vec<StepView>, pub step: WizardStep, pub minimized: bool,
    pub header_action: HeaderAction,
    pub body: WizardBody,
    pub footer: FooterView,
}
pub enum WizardStep { Frames, Method, Processing }
pub enum StepState { Done, Current, Upcoming }
pub struct StepView { pub number: u8, pub label: String, pub state: StepState }
pub enum HeaderAction { Close(ActionView), Minimize(ActionView) }
pub enum WizardBody { Frames(FramesView), Method(MethodView), Processing(ProcessingView) }
pub struct FooterView { pub message: Option<MessageView>, pub buttons: Vec<FooterButton> }
pub enum MessageKind { Information, Busy, Warning, Error }
pub struct MessageView { pub text: String, pub tone: Tone, pub kind: MessageKind }
pub enum FooterAction { Back, Next, Start, Minimize, Cancel, OpenOutputFolder, Close }
pub struct FooterButton { pub action: FooterAction, pub label: String, pub enabled: bool, pub emphasis: Emphasis }

pub struct FramesView { pub introduction: String, pub groups: Vec<FrameGroupView> }
pub struct FrameGroupView { pub group: GroupId, pub title: String, pub summary: String, pub error: Option<String>,
    pub quick_actions: Vec<ActionView> /* "All on", "All off", "Invert" */, pub frames: Vec<FrameCardView> }
pub struct FrameCardView { pub item: ItemId, pub index_label: String, pub name: String, pub on: bool, pub broken: Option<String> /* "Can't decode" */, pub enabled: bool, pub accessible_label: String }
pub enum FramesOperation { AllOn, AllOff, Invert }   // decodable frames only

pub enum TransformChoice { Auto, Reposition, ScaleTranslation, Similarity, Perspective }
pub enum FusionChoice { DepthMap, Pyramid }
pub enum ParameterKey { SmoothingRadius, TransitionWidth, PyramidLevels, ActivityWindow }
pub struct ChoiceView<K> { pub key: K, pub label: String, pub description: String, pub default_label: Option<String>, pub selected: bool }
pub struct ChoiceGroupView<K> { pub title: String, pub description: String, pub options: Vec<ChoiceView<K>> }
pub struct SegmentView { pub label: String, pub value: f64, pub selected: bool }
pub enum ParameterView {
    Slider { key: ParameterKey, label: String, value: f64, minimum: f64, maximum: f64, step: f64,
             value_text: String, minimum_text: String, maximum_text: String, help: String, modified: bool },
    Segmented { key: ParameterKey, label: String, options: Vec<SegmentView>, help: String, modified: bool },
}
pub struct MethodView {
    pub introduction: String, pub reset: ActionView,
    pub alignment: ChoiceGroupView<TransformChoice>, pub fusion: ChoiceGroupView<FusionChoice>,
    pub parameters: Vec<ParameterView>,
}

pub struct ProcessingView {
    pub heading: String,                        // "Stacking 3 groups" / "Batch finished" / "Batch cancelled"
    pub summary: String,                        // "1 of 3 done · Group 2 checking frames", "2 stacked · 1 failed · re-fusing Group 1"
    pub output_directory: String, pub fraction: f32, pub tone: Tone,
    pub rows: Vec<RunRowView>,
}
pub struct RunRowView {
    pub group: GroupId, pub title: String, pub frames_text: String,   // "31 frames in" / "21 of 23 fused"
    pub thumbnail: Option<ItemId>, pub dimmed: bool, pub chip: ChipView,
    pub phases: Vec<PhaseView>,                 // Align (or "Align · reused"), Check frames, Fuse
    pub detail: RunDetail, pub check_summary: Option<CheckSummaryView>,
    pub reveal: Option<ActionView>, pub left_out: Option<LeftOutView>,
}
pub enum PhaseState { Pending, Current, Done, Failed }
pub struct PhaseView { pub label: String, pub state: PhaseState }
pub struct CheckSummaryView { pub label: Option<String>, pub excluded_text: String, pub suspect_text: String } // "Frame check:" (rows only), "2 excluded", "1 suspect"
pub enum RunDetail {
    Text { text: String, tone: Tone },          // "Waiting for Group 2", "Cancelled. Nothing was written."
    Progress(ProgressView),                     // "Aligning frames" "14 / 32"; "Checking frames for outliers" "14 / 31"; "Fusing with the depth map" "62%"; "Re-fusing with the saved alignment" "40%"
    Output { path_text: String },               // "stacked/<stem>_stack.tif" (AD-011)
    Failure { reason: String },
}
pub struct LeftOutView {
    pub label: String, pub expanded: bool,      // "Frames left out"
    pub summary: CheckSummaryView,
    pub rows: Vec<LeftOutRowView>,
    pub note: String,                           // "Changes ready. Re-fuse reuses this group’s alignment…"
    pub refuse: ActionView,                     // "Re-fuse group" / "Re-fusing…", enabled only when a switch differs
}
pub struct LeftOutRowView {
    pub item: ItemId, pub name: String, pub index_label: String,   // "Frame #18"
    pub badge: ChipView,                        // "Excluded" (danger) / "Suspect" (warning)
    pub reason: String, pub warning: Option<String>,               // "Used in the fusion. Check this area in the result."
    pub metrics_text: String,                   // "scene match 0.41 · local motion 7.2% of area" (AD-014)
    pub used: bool, pub changed: bool, pub enabled: bool, pub toggle_label: String, // "Used" / "Left out"
    pub accessible_label: String,
}
```

(The disclosure is core state through `Command::ToggleLeftOut`; the first done group with left-out frames starts expanded, as `WizDone.dc.html` draws it.)

### Boundary rules

1. `stacker-ui/src` and `stacker-ui/tests` reference `stacker_core` only as `stacker_core::api::…` (tests may add `stacker_core::testkit::…`). `tests/boundary.rs` reads every `.rs` file under both and fails on any other `stacker_core::` path or `use stacker_core::{` group that names another module.
2. View-data is owned and cloneable; nothing borrowed from the session escapes `api`.
3. No core worker type (`Session`, `Wizard`, `BatchState`, `CancelToken`, `Inbox`, `FrameSource`, `AnalysisEvent`, …) appears in an `api` signature; `tests/api/api_surface.rs` in the core lists the public items of `api` and compares them with the list above.
4. All copy lives in `api::present::text` as functions (`fn frames_will_be_stacked(k) -> String`), one per sentence, each asserted by a core test with the spec's exact text.
5. The UI never formats a number into a sentence and never counts a list for display.
