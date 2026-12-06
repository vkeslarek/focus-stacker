//! T50: the loading and grouping card (SCRB-02, Browser AC 3-5).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement, TestAppContext};
use stacker_core::api::{CalloutView, Command};
use stacker_ui::fixtures::Artboard;
use stacker_ui::widgets::GroupingCallout;
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};

/// The Stop button of the grouping callout sends the cancel command.
#[gpui_kit::test]
fn grouping_stop_button_cancels(cx: &mut TestAppContext) {
    // The loading card has no Stop: grouping has not started.
    let loading = Artboard::Loading.fixture().browser.callout.expect("a card");
    assert!(matches!(loading, CalloutView::Information { .. }));
    let (dispatch, log) = CommandRecorder::recording();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 160.0, move |_, _| {
        GroupingCallout::new(&loading, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(ProbeWindow::at("callout", "title")).label(),
            Some("21 photos, nothing grouped yet")
        );
        assert!(window.try_find("stop-grouping").is_none());
    })
    .unwrap();

    // The grouping card shows its progress and Stop sends StopGrouping.
    let grouping = Artboard::Grouping
        .fixture()
        .browser
        .callout
        .expect("a card");
    let (dispatch, log2) = CommandRecorder::recording();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 160.0, move |_, _| {
        GroupingCallout::new(&grouping, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(ProbeWindow::at("callout", "title")).label(),
            Some("Grouping 21 photos…")
        );
        assert_eq!(
            window.find(ProbeWindow::at("callout", "value")).label(),
            Some("46%")
        );
        assert_eq!(window.find("stop-grouping").label(), Some("Stop"));
        window.click("stop-grouping", cx);
    })
    .unwrap();
    assert_eq!(*log2.borrow(), vec![Command::StopGrouping]);
    assert!(log.borrow().is_empty());
}
