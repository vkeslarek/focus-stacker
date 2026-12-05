//! T54: the docked batch bar (SCRB-03, Browser AC 11 and 13).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, ElementId, IntoElement, TestAppContext};
use stacker_core::api::Command;
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::BatchBar;
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};

/// The element ids of the batch bar.
struct BatchBarIds;

impl BatchBarIds {
    /// The id of the part `name` of the batch bar.
    fn at(name: &'static str) -> ElementId {
        ProbeWindow::at("batch-bar", name)
    }
}

#[gpui_kit::test]
fn batch_bar_show_and_cancel(cx: &mut TestAppContext) {
    let mut view = fixture(Artboard::Locked).batch_bar.expect("a batch bar");
    let (dispatch, log) = CommandRecorder::recording();
    let shown = std::rc::Rc::new(std::cell::RefCell::new(view.clone()));
    let source = shown.clone();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 120.0, move |_, _| {
        BatchBar::new(&source.borrow(), dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        // The bar reads as the Locked capture: title, detail with phase and count, done text.
        assert_eq!(w.find(BatchBarIds::at("state")).label(), Some("Running"));
        assert_eq!(
            w.find(BatchBarIds::at("title")).label(),
            Some("Focus stacking")
        );
        assert_eq!(
            w.find(BatchBarIds::at("detail")).label(),
            Some("Group 2 · Checking frames… 14 / 31")
        );
        assert_eq!(
            w.find(BatchBarIds::at("value")).label(),
            Some("1 of 3 done")
        );
        assert_eq!(w.find("batch-show").label(), Some("Show"));
        assert_eq!(w.find("batch-cancel").label(), Some("Cancel"));
        // Show restores the wizard; Cancel cancels the batch.
        w.click("batch-show", cx);
        w.click("batch-cancel", cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![Command::RestoreWizard, Command::CancelBatch]
    );

    // Once the batch has finished the bar is done and offers Show only.
    view.running = false;
    view.cancel = None;
    view.done_text = "3 of 3 done".into();
    *shown.borrow_mut() = view;
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(BatchBarIds::at("state")).label(), Some("Finished"));
        assert_eq!(
            w.find(BatchBarIds::at("value")).label(),
            Some("3 of 3 done")
        );
        assert!(w.try_find("batch-cancel").is_none());
        w.click("batch-show", cx);
    })
    .unwrap();
    assert_eq!(log.borrow().len(), 3);
    assert_eq!(log.borrow()[2], Command::RestoreWizard);
}
