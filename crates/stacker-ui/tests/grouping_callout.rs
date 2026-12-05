//! T50: the loading and grouping card (SCRB-02, Browser AC 3-5).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, ElementId, IntoElement, TestAppContext};
use stacker_core::api::{CalloutView, Command};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::GroupingCallout;
use stacker_ui_fixtures::{CommandRecorder, WidgetProbe};

fn at(root: &'static str, name: &'static str) -> ElementId {
    (ElementId::from(root), name).into()
}

#[gpui_kit::test]
fn grouping_stop_button_cancels(cx: &mut TestAppContext) {
    // The loading card has no Stop: grouping has not started.
    let loading = fixture(Artboard::Loading).browser.callout.expect("a card");
    assert!(matches!(loading, CalloutView::Info { .. }));
    let (dispatch, log) = CommandRecorder::recording();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 160.0, move |_, _| {
        GroupingCallout::new(&loading, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(at("callout", "title")).label(),
            Some("21 photos, nothing grouped yet")
        );
        assert!(w.try_find("stop-grouping").is_none());
    })
    .unwrap();

    // The grouping card shows its progress and Stop sends StopGrouping.
    let grouping = fixture(Artboard::Grouping).browser.callout.expect("a card");
    let (dispatch, log2) = CommandRecorder::recording();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 160.0, move |_, _| {
        GroupingCallout::new(&grouping, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(at("callout", "title")).label(),
            Some("Grouping 21 photos…")
        );
        assert_eq!(w.find(at("callout", "value")).label(), Some("46%"));
        assert_eq!(w.find("stop-grouping").label(), Some("Stop"));
        w.click("stop-grouping", cx);
    })
    .unwrap();
    assert_eq!(*log2.borrow(), vec![Command::StopGrouping]);
    assert!(log.borrow().is_empty());
}
