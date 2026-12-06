//! View-data for every artboard state of the picture list (U16): the screens
//! and the pictures example render these without a core, so a transient state
//! (grouping at 46%, a batch at 62%) can be held still.

mod browser;
mod shared;
mod wizard_frames;
mod wizard_method;
mod wizard_processing;
use browser::{browse, empty, grouping, loading, locked};
use stacker_core::api::*;
use wizard_frames::wizard_frames;
use wizard_method::wizard_method;
use wizard_processing::{Run, wizard_processing};

/// One state of the Claude Design canvas this feature keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artboard {
    Main,
    Loading,
    Grouping,
    Empty,
    Drag,
    Regroup,
    Locked,
    NavConfirm,
    Light,
    Wizard,
    WizFrames,
    WizError,
    WizMethod,
    WizPyramid,
    WizProcessing,
    WizDone,
    WizRefuse,
}

impl Artboard {
    /// Every artboard, in the canvas order.
    pub const ALL: [Artboard; 17] = [
        Artboard::Main,
        Artboard::Loading,
        Artboard::Grouping,
        Artboard::Empty,
        Artboard::Drag,
        Artboard::Regroup,
        Artboard::Locked,
        Artboard::NavConfirm,
        Artboard::Light,
        Artboard::Wizard,
        Artboard::WizFrames,
        Artboard::WizError,
        Artboard::WizMethod,
        Artboard::WizPyramid,
        Artboard::WizProcessing,
        Artboard::WizDone,
        Artboard::WizRefuse,
    ];

    /// The artboard's file stem, as `--state` names it.
    pub fn name(self) -> &'static str {
        match self {
            Artboard::Main => "Main",
            Artboard::Loading => "Loading",
            Artboard::Grouping => "Grouping",
            Artboard::Empty => "Empty",
            Artboard::Drag => "Drag",
            Artboard::Regroup => "Regroup",
            Artboard::Locked => "Locked",
            Artboard::NavConfirm => "NavConfirm",
            Artboard::Light => "Light",
            Artboard::Wizard => "Wizard",
            Artboard::WizFrames => "WizFrames",
            Artboard::WizError => "WizError",
            Artboard::WizMethod => "WizMethod",
            Artboard::WizPyramid => "WizPyramid",
            Artboard::WizProcessing => "WizProcessing",
            Artboard::WizDone => "WizDone",
            Artboard::WizRefuse => "WizRefuse",
        }
    }

    /// The artboard called `name`, case-insensitively.
    pub fn from_name(name: &str) -> Option<Artboard> {
        Artboard::ALL
            .into_iter()
            .find(|a| a.name().eq_ignore_ascii_case(name))
    }

    /// The window size the canvas draws it at.
    pub fn size(self) -> (u32, u32) {
        match self {
            Artboard::Main
            | Artboard::Drag
            | Artboard::Locked
            | Artboard::Regroup
            | Artboard::Light
            | Artboard::WizMethod
            | Artboard::WizProcessing
            | Artboard::WizDone => (1440, 900),
            _ => (1280, 800),
        }
    }
}

/// Everything the app shows in one state: what the core's views would hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub artboard: Artboard,
    pub theme: ThemeChoice,
    pub browser: BrowserView,
    pub wizard: Option<WizardView>,
    pub batch_bar: Option<BatchBarView>,
    pub confirmation: Option<Confirmation>,
    /// The drag ghost while frames are dragged over a group.
    pub drag: Option<DragPreview>,
}

/// The fixture of `artboard`.
pub fn fixture(artboard: Artboard) -> Fixture {
    let mut f = Fixture {
        artboard,
        theme: ThemeChoice::Dark,
        browser: browse(),
        wizard: None,
        batch_bar: None,
        confirmation: None,
        drag: None,
    };
    match artboard {
        Artboard::Main => {}
        Artboard::Loading => f.browser = loading(),
        Artboard::Grouping => f.browser = grouping(),
        Artboard::Empty => f.browser = empty(),
        Artboard::Drag => {
            f.drag = Some(DragPreview {
                allowed: true,
                count: 2,
                images: vec![ItemId(18), ItemId(19)],
                caption: "Move 2 frames to Group 2".into(),
                drop_hint: "Drop to add 2 frames to Group 2".into(),
            });
            for s in &mut f.browser.sections {
                s.accepts_drop = s.key != SectionKey::Ungrouped;
            }
        }
        Artboard::Regroup => {
            f.confirmation = Some(Confirmation {
                kind: ConfirmKind::Regroup,
                title: "Regroup will replace your manual edits".into(),
                body: "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.".into(),
                cancel_label: "Keep my groups".into(),
                confirm_label: "Regroup".into(),
                destructive: true,
            })
        }
        Artboard::Locked => locked(&mut f),
        Artboard::NavConfirm => {
            locked(&mut f);
            f.confirmation = Some(Confirmation {
                kind: ConfirmKind::LeaveDuringBatch,
                title: "Cancel the stacking batch?".into(),
                body: "Opening another folder stops the batch. Group 1 is already saved. Group 2 (checking frames) and Group 3 (queued) will be cancelled.".into(),
                cancel_label: "Keep stacking".into(),
                confirm_label: "Cancel batch and leave".into(),
                destructive: true,
            });
        }
        Artboard::Light => f.theme = ThemeChoice::Light,
        Artboard::Wizard | Artboard::WizFrames => {
            f.wizard = Some(wizard_frames(&[5, 5, 5], None));
        }
        Artboard::WizError => f.wizard = Some(wizard_frames(&[5, 1, 5], Some(1))),
        Artboard::WizMethod => f.wizard = Some(wizard_method(false)),
        Artboard::WizPyramid => f.wizard = Some(wizard_method(true)),
        Artboard::WizProcessing => f.wizard = Some(wizard_processing(Run::Running)),
        Artboard::WizDone => f.wizard = Some(wizard_processing(Run::Done)),
        Artboard::WizRefuse => f.wizard = Some(wizard_processing(Run::Refusing)),
    }
    f
}
