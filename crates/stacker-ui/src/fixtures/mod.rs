//! View-data for every artboard state of the picture list (U16): the screens
//! and the pictures example render these without a core, so a transient state
//! (grouping at 46%, a batch at 62%) can be held still.

mod browser;
mod shared;
mod wizard_frames;
mod wizard_method;
mod wizard_processing;
use browser::BrowserFixtures;
use shared::ViewParts;
use stacker_core::api::*;
use wizard_frames::FramesFixtures;
use wizard_method::MethodFixtures;
use wizard_processing::{ProcessingFixtures, Run};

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
    NavigationConfirm,
    Light,
    Wizard,
    WizardFrames,
    WizardError,
    WizardMethod,
    WizardPyramid,
    WizardProcessing,
    WizardDone,
    WizardRefuse,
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
        Artboard::NavigationConfirm,
        Artboard::Light,
        Artboard::Wizard,
        Artboard::WizardFrames,
        Artboard::WizardError,
        Artboard::WizardMethod,
        Artboard::WizardPyramid,
        Artboard::WizardProcessing,
        Artboard::WizardDone,
        Artboard::WizardRefuse,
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
            Artboard::NavigationConfirm => "NavConfirm",
            Artboard::Light => "Light",
            Artboard::Wizard => "Wizard",
            Artboard::WizardFrames => "WizFrames",
            Artboard::WizardError => "WizError",
            Artboard::WizardMethod => "WizMethod",
            Artboard::WizardPyramid => "WizPyramid",
            Artboard::WizardProcessing => "WizProcessing",
            Artboard::WizardDone => "WizDone",
            Artboard::WizardRefuse => "WizRefuse",
        }
    }

    /// The artboard called `name`, case-insensitively.
    pub fn from_name(name: &str) -> Option<Artboard> {
        Artboard::ALL
            .into_iter()
            .find(|artboard| artboard.name().eq_ignore_ascii_case(name))
    }

    /// The window size the canvas draws it at.
    pub fn size(self) -> (u32, u32) {
        match self {
            Artboard::Main
            | Artboard::Drag
            | Artboard::Locked
            | Artboard::Regroup
            | Artboard::Light
            | Artboard::WizardMethod
            | Artboard::WizardProcessing
            | Artboard::WizardDone => (1440, 900),
            _ => (1280, 800),
        }
    }
}

/// Everything the application shows in one state: what the core's views would hold.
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

impl Artboard {
    /// The fixture of this artboard.
    pub fn fixture(self) -> Fixture {
        let mut fixture = Fixture::initial(self);
        match self {
            Artboard::Main => {}
            Artboard::Loading => fixture.browser = BrowserFixtures::loading(),
            Artboard::Grouping => fixture.browser = BrowserFixtures::grouping(),
            Artboard::Empty => fixture.browser = BrowserFixtures::empty(),
            Artboard::Drag => fixture.drag_over_group(),
            Artboard::Regroup => fixture.ask_to_regroup(),
            Artboard::Locked => fixture.lock(),
            Artboard::NavigationConfirm => {
                fixture.lock();
                fixture.ask_to_leave();
            }
            Artboard::Light => fixture.theme = ThemeChoice::Light,
            Artboard::Wizard | Artboard::WizardFrames => {
                fixture.wizard = Some(FramesFixtures::wizard(&[5, 5, 5], None));
            }
            Artboard::WizardError => {
                fixture.wizard = Some(FramesFixtures::wizard(&[5, 1, 5], Some(1)));
            }
            Artboard::WizardMethod => fixture.wizard = Some(MethodFixtures::wizard(false)),
            Artboard::WizardPyramid => fixture.wizard = Some(MethodFixtures::wizard(true)),
            Artboard::WizardProcessing => {
                fixture.wizard = Some(ProcessingFixtures::wizard(Run::Running));
            }
            Artboard::WizardDone => fixture.wizard = Some(ProcessingFixtures::wizard(Run::Done)),
            Artboard::WizardRefuse => {
                fixture.wizard = Some(ProcessingFixtures::wizard(Run::Refusing));
            }
        }
        fixture
    }
}

impl Fixture {
    /// The browse state of `artboard`, with no wizard, batch bar, confirmation or drag.
    fn initial(artboard: Artboard) -> Fixture {
        Fixture {
            artboard,
            theme: ThemeChoice::Dark,
            browser: BrowserFixtures::browse(),
            wizard: None,
            batch_bar: None,
            confirmation: None,
            drag: None,
        }
    }

    /// Two frames dragged over Group 2: the ghost, and every group but Ungrouped takes the drop.
    fn drag_over_group(&mut self) {
        self.drag = Some(DragPreview {
            allowed: true,
            count: 2,
            images: vec![ItemId(18), ItemId(19)],
            caption: "Move 2 frames to Group 2".into(),
            drop_hint: "Drop to add 2 frames to Group 2".into(),
        });
        for section in &mut self.browser.sections {
            section.accepts_drop = section.key != SectionKey::Ungrouped;
        }
    }

    /// The confirmation that Group Automatically replaces the manual edits.
    fn ask_to_regroup(&mut self) {
        self.confirmation = Some(Confirmation {
            kind: ConfirmKind::Regroup,
            title: "Regroup will replace your manual edits".into(),
            body: "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.".into(),
            cancel_label: "Keep my groups".into(),
            confirm_label: "Regroup".into(),
            destructive: true,
        })
    }

    /// The confirmation that opening another folder cancels the running batch.
    fn ask_to_leave(&mut self) {
        self.confirmation = Some(Confirmation {
            kind: ConfirmKind::LeaveDuringBatch,
            title: "Cancel the stacking batch?".into(),
            body: "Opening another folder stops the batch. Group 1 is already saved. Group 2 (checking frames) and Group 3 (queued) will be cancelled.".into(),
            cancel_label: "Keep stacking".into(),
            confirm_label: "Cancel batch and leave".into(),
            destructive: true,
        });
    }

    /// A batch is running: Group 1 to 3 are locked and the wizard is minimized.
    fn lock(&mut self) {
        let mut browser = BrowserFixtures::browse();
        browser.toolbar.stack_action = None;
        browser.selection = None;
        browser.status.selection = None;
        for section in browser.sections.iter_mut().take(3) {
            section.lock_note = Some("Locked while stacking".into());
            if let Some(check) = &mut section.check {
                check.enabled = false;
            }
            if let Some(delete) = &mut section.delete {
                delete.enabled = false;
                delete.tooltip = Some("Locked while this group is in the stacking batch".into());
            }
            for tile in &mut section.tiles {
                tile.interactive = false;
            }
        }
        self.browser = browser;
        self.batch_bar = Some(BatchBarView {
            title: "Focus stacking".into(),
            detail: "Group 2 · Checking frames… 14 / 31".into(),
            fraction: 0.46,
            done_text: "1 of 3 done".into(),
            running: true,
            show: ViewParts::action("Show", true),
            cancel: Some(ViewParts::action("Cancel", true)),
        });
    }
}
