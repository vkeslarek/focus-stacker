//! T62: the Processing step (SCRW-03, Wizard AC 11, 14, 15).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement as _, TestAppContext};
use stacker_core::api::{ProcessingView, WizardBody};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::screens::ProcessingStep;
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};
use std::rc::Rc;

fn view_of(artboard: Artboard) -> ProcessingView {
    let WizardBody::Processing(p) = fixture(artboard).wizard.expect("a wizard").body else {
        panic!("the Processing step");
    };
    p
}

fn draw(cx: &mut TestAppContext, view: ProcessingView) -> gpui_kit::AnyWindowHandle {
    let (dispatch, _log) = CommandRecorder::recording();
    WidgetProbe::open(cx, 1280.0, 1000.0, move |_, _| {
        ProcessingStep::new(&view, Rc::new(|_, _| None), dispatch.clone()).into_any_element()
    })
    .0
}

#[gpui_kit::test]
fn processing_step_renders_rows(cx: &mut TestAppContext) {
    // WizProcessing: heading, summary, folder, bar and one row per group.
    let view = view_of(Artboard::WizProcessing);
    let window = draw(cx, view.clone());
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find("processing-heading").label(),
            Some("Stacking 3 groups")
        );
        assert_eq!(
            w.find("processing-summary").label(),
            Some(view.summary.as_str())
        );
        assert_eq!(
            w.find("processing-output").label(),
            Some(view.output_dir.as_str())
        );
        assert!(
            w.try_find(ProbeWindow::at_element("processing-progress", "track"))
                .is_some()
        );
        for row in &view.rows {
            assert_eq!(
                w.find(ProbeWindow::at_element(("run", row.group.0), "title"))
                    .label(),
                Some(row.title.as_str())
            );
        }
        assert_eq!(view.rows.len(), 3);
        // A running batch has no frames-left-out panel yet.
        assert!(w.try_find(("left-out", 1u32)).is_none());
    })
    .unwrap();

    // WizDone: the finished batch, with the panel under the first done row.
    let view = view_of(Artboard::WizDone);
    let window = draw(cx, view.clone());
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("processing-heading").label(), Some("Batch finished"));
        assert_eq!(
            w.find("processing-summary").label(),
            Some("2 stacked · 1 failed")
        );
        assert_eq!(
            w.find(("run-failure", 3u32)).label(),
            Some("The frames could not be aligned.")
        );
        assert_eq!(w.find(("left-out", 1u32)).label(), Some("Frames left out"));
        assert!(w.try_find(("left-out", 2u32)).is_none());
    })
    .unwrap();
}
