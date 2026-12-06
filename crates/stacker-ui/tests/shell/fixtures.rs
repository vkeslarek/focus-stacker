//! T46: fixtures cover every artboard state of the picture list (U16).
#![cfg(feature = "fixtures")]

use stacker_core::api::*;
use stacker_ui::fixtures::Artboard;
use std::path::Path;

/// The artboard states, by name, that the fixtures must cover.
const STATES: [&str; 17] = [
    "Main",
    "Loading",
    "Grouping",
    "Empty",
    "Drag",
    "Regroup",
    "Locked",
    "NavConfirm",
    "Light",
    "Wizard",
    "WizFrames",
    "WizError",
    "WizMethod",
    "WizPyramid",
    "WizProcessing",
    "WizDone",
    "WizRefuse",
];

/// Reads the wizard view-data of a fixture.
struct WizardFixture;

impl WizardFixture {
    /// The Method step `fixture` shows.
    fn method_view(fixture: &stacker_ui::fixtures::Fixture) -> &MethodView {
        match &fixture.wizard.as_ref().expect("a wizard").body {
            WizardBody::Method(method_view) => method_view,
            other => panic!("not method: {other:?}"),
        }
    }

    /// The Processing step `fixture` shows.
    fn processing_view(fixture: &stacker_ui::fixtures::Fixture) -> &ProcessingView {
        match &fixture.wizard.as_ref().expect("a wizard").body {
            WizardBody::Processing(processing_view) => processing_view,
            other => panic!("not processing: {other:?}"),
        }
    }
}

/// Every artboard state has a fixture, its capture exists and it has a toolbar.
#[test]
fn fixtures_cover_every_artboard_state() {
    // Every kept artboard of the canvas has a fixture, and its capture exists.
    let captures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.specs/features/ui-design-system/captures/claude-design");
    assert_eq!(Artboard::ALL.len(), STATES.len());
    for name in STATES {
        let artboard = Artboard::from_name(name).unwrap_or_else(|| panic!("no fixture {name}"));
        assert_eq!(artboard.name(), name);
        // The captures live only in the maintainer's checkout (`.specs/` is not tracked).
        if captures.exists() {
            assert!(captures.join(format!("{name}.dc.html")).exists(), "{name}");
        }
        let fixture = artboard.fixture();
        assert_eq!(fixture.artboard, artboard);
        assert!(
            !fixture.browser.toolbar.crumbs.is_empty(),
            "{name} has a toolbar"
        );
    }
}

/// The fixtures of the main window states hold the view-data of their state.
#[test]
fn main_window_fixtures_show_state_data() {
    let main = Artboard::Main.fixture();
    assert_eq!(main.theme, ThemeChoice::Dark);
    assert!(main.wizard.is_none() && main.confirmation.is_none() && main.batch_bar.is_none());
    assert!(main.browser.toolbar.stack_action.is_some());
    assert!(main.browser.selection.is_some());
    assert!(
        main.browser
            .sections
            .iter()
            .flat_map(|section| &section.tiles)
            .any(|tile| matches!(tile.state, TileState::Error { .. }))
    );

    let loading = Artboard::Loading.fixture();
    assert!(matches!(
        loading.browser.callout,
        Some(CalloutView::Information { .. })
    ));
    assert!(loading.browser.sections[0].loading.is_some());
    assert!(
        loading.browser.sections[0]
            .tiles
            .iter()
            .any(|tile| tile.state == TileState::Loading)
    );

    let grouping = Artboard::Grouping.fixture();
    match grouping.browser.callout {
        Some(CalloutView::Progress { value_text, .. }) => assert_eq!(value_text, "46%"),
        other => panic!("no progress callout: {other:?}"),
    }
    assert!(matches!(
        grouping.browser.toolbar.group_button,
        GroupButtonView::Running { .. }
    ));

    let empty = Artboard::Empty.fixture();
    assert_eq!(
        empty.browser.empty.unwrap().title,
        "No images in this folder"
    );
    assert!(empty.browser.sections.is_empty());

    let drag = Artboard::Drag.fixture().drag.expect("a drag ghost");
    assert!(drag.allowed && drag.count == 2 && drag.images.len() == 2);

    let regroup = Artboard::Regroup
        .fixture()
        .confirmation
        .expect("a question");
    assert_eq!(regroup.kind, ConfirmKind::Regroup);

    let locked = Artboard::Locked.fixture();
    assert!(locked.batch_bar.as_ref().is_some_and(|bar| bar.running));
    assert!(locked.browser.toolbar.stack_action.is_none());
    assert_eq!(
        locked.browser.sections[0].lock_note.as_deref(),
        Some("Locked while stacking")
    );

    let navigation = Artboard::NavigationConfirm.fixture();
    assert_eq!(
        navigation.confirmation.expect("a question").kind,
        ConfirmKind::LeaveDuringBatch
    );
    assert!(navigation.batch_bar.is_some());

    assert_eq!(Artboard::Light.fixture().theme, ThemeChoice::Light);
}

/// The fixtures of the Frames step hold its view-data.
#[test]
fn wizard_frames_fixtures_show_step_data() {
    for artboard in [Artboard::Wizard, Artboard::WizardFrames] {
        let window = artboard.fixture().wizard.expect("a wizard");
        assert_eq!(window.step, WizardStep::Frames);
        assert!(matches!(&window.body, WizardBody::Frames(v) if v.groups.len() == 3));
        assert!(
            window
                .footer
                .buttons
                .iter()
                .any(|button| button.action == FooterAction::Next && button.enabled)
        );
    }

    let window = Artboard::WizardError.fixture().wizard.expect("a wizard");
    let WizardBody::Frames(frames) = &window.body else {
        panic!("frames")
    };
    assert_eq!(
        frames.groups[1].error.as_deref(),
        Some("Group 2 needs at least 2 frames")
    );
    assert!(
        window
            .footer
            .buttons
            .iter()
            .any(|button| button.action == FooterAction::Next && !button.enabled)
    );
    assert_eq!(
        window.footer.message.as_ref().unwrap().text,
        "Group 2 needs at least 2 frames"
    );
}

/// The fixtures of the Method and Processing steps hold their view-data.
#[test]
fn wizard_method_and_processing_fixtures_show_step_data() {
    let depth = Artboard::WizardMethod.fixture();
    assert!(WizardFixture::method_view(&depth).fusion.options[0].selected);
    assert_eq!(WizardFixture::method_view(&depth).parameters.len(), 2);
    let pyramid = Artboard::WizardPyramid.fixture();
    assert!(WizardFixture::method_view(&pyramid).fusion.options[1].selected);
    assert!(matches!(
        &WizardFixture::method_view(&pyramid).parameters[0],
        ParameterView::Slider {
            key: ParameterKey::PyramidLevels,
            ..
        }
    ));
    assert!(
        matches!(&WizardFixture::method_view(&pyramid).parameters[1], ParameterView::Segmented { options, .. } if options.len() == 3)
    );

    let running = Artboard::WizardProcessing.fixture();
    assert_eq!(
        WizardFixture::processing_view(&running).summary,
        "1 of 3 done · Group 2 checking frames"
    );
    assert!(matches!(
        WizardFixture::processing_view(&running).rows[1].detail,
        RunDetail::Progress(_)
    ));

    let done = Artboard::WizardDone.fixture();
    assert_eq!(
        WizardFixture::processing_view(&done).heading,
        "Batch finished"
    );
    assert_eq!(
        WizardFixture::processing_view(&done).summary,
        "2 stacked · 1 failed"
    );
    assert!(
        done.wizard
            .as_ref()
            .unwrap()
            .steps
            .iter()
            .all(|step| step.state == StepState::Done)
    );
    assert!(matches!(
        WizardFixture::processing_view(&done).rows[2].detail,
        RunDetail::Failure { .. }
    ));

    let refuse = Artboard::WizardRefuse.fixture();
    assert_eq!(
        WizardFixture::processing_view(&refuse).summary,
        "2 stacked · 1 failed · re-fusing Group 1"
    );
    let first = &WizardFixture::processing_view(&refuse).rows[0];
    assert_eq!(first.chip.label, "Re-fusing");
    assert_eq!(first.phases[0].label, "Align · reused");
    assert_eq!(first.left_out.as_ref().unwrap().refuse.label, "Re-fusing…");
    assert!(
        first
            .left_out
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .all(|row| !row.enabled)
    );
}
