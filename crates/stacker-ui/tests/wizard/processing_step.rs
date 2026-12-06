//! T62: the Processing step (SCRW-03, Wizard AC 11, 14, 15).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement as _, TestAppContext};
use stacker_core::api::{ProcessingView, WizardBody};
use stacker_ui::fixtures::Artboard;
use stacker_ui::screens::ProcessingStep;
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};
use std::rc::Rc;

/// Draws the Processing step from view-data.
struct ProcessingStepProbe;

impl ProcessingStepProbe {
    /// The Processing step view-data of `artboard`.
    fn view_of(artboard: Artboard) -> ProcessingView {
        let WizardBody::Processing(processing) = artboard.fixture().wizard.expect("a wizard").body
        else {
            panic!("the Processing step");
        };
        processing
    }

    /// Opens a headless window that draws the Processing step from `view`.
    fn draw(cx: &mut TestAppContext, view: ProcessingView) -> gpui_kit::AnyWindowHandle {
        let (dispatch, _log) = CommandRecorder::recording();
        WidgetProbe::open(cx, 1280.0, 1000.0, move |_, _| {
            ProcessingStep::new(&view, Rc::new(|_, _| None), dispatch.clone()).into_any_element()
        })
        .0
    }
}

/// The Processing step renders the rows of its view-data.
#[gpui_kit::test]
fn processing_step_renders_rows(cx: &mut TestAppContext) {
    // WizardProcessing: heading, summary, folder, bar and one row per group.
    let view = ProcessingStepProbe::view_of(Artboard::WizardProcessing);
    let window = ProcessingStepProbe::draw(cx, view.clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("processing-heading").label(),
            Some("Stacking 3 groups")
        );
        assert_eq!(
            window.find("processing-summary").label(),
            Some(view.summary.as_str())
        );
        assert_eq!(
            window.find("processing-output").label(),
            Some(view.output_directory.as_str())
        );
        assert!(
            window
                .try_find(ProbeWindow::at_element("processing-progress", "track"))
                .is_some()
        );
        for row in &view.rows {
            assert_eq!(
                window
                    .find(ProbeWindow::at_element(("run", row.group.0), "title"))
                    .label(),
                Some(row.title.as_str())
            );
        }
        assert_eq!(view.rows.len(), 3);
        // A running batch has no frames-left-out panel yet.
        assert!(window.try_find(("left-out", 1u32)).is_none());
    })
    .unwrap();

    // WizardDone: the finished batch, with the panel under the first done row.
    let view = ProcessingStepProbe::view_of(Artboard::WizardDone);
    let window = ProcessingStepProbe::draw(cx, view.clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("processing-heading").label(),
            Some("Batch finished")
        );
        assert_eq!(
            window.find("processing-summary").label(),
            Some("2 stacked · 1 failed")
        );
        assert_eq!(
            window.find(("run-failure", 3u32)).label(),
            Some("The frames could not be aligned.")
        );
        assert_eq!(
            window.find(("left-out", 1u32)).label(),
            Some("Frames left out")
        );
        assert!(window.try_find(("left-out", 2u32)).is_none());
    })
    .unwrap();
}
