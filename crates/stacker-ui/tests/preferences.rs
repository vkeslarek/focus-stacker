//! T65: the empty Preferences modal (SCRB-01, Browser AC 17, AD-016).

mod widget_support;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use widget_support::{open_shell, settle, thumbs_ready, with_window};

fn dialog_open(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> bool {
    with_window(cx, window, |w, _| {
        w.try_find("preferences-dialog").is_some()
    })
}

#[gpui_kit::test]
fn preferences_opens_empty_modal_and_closes(cx: &mut TestAppContext) {
    let dir = widget_support::temp_dir("prefs_modal");
    widget_support::bracket(&dir, "f", 3, 1_000);
    let (window, shell) = open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));
    assert!(!dialog_open(cx, window), "closed until asked");

    // The toolbar button opens it, titled and with nothing else but Close.
    with_window(cx, window, |w, cx| w.click("preferences", cx));
    with_window(cx, window, |w, _| {
        assert!(w.try_find("preferences-dialog").is_some());
        assert_eq!(w.find("preferences-title").label(), Some("Preferences"));
        assert_eq!(w.find("preferences-close").label(), Some("Close"));
        assert!(
            w.try_find(widget_support::at("preferences-dialog", "body"))
                .is_none(),
            "the modal has no settings yet"
        );
    });

    // Close closes it.
    with_window(cx, window, |w, cx| w.click("preferences-close", cx));
    assert!(!dialog_open(cx, window), "Close closes the modal");

    // Escape closes it too.
    with_window(cx, window, |w, cx| w.click("preferences", cx));
    assert!(dialog_open(cx, window));
    with_window(cx, window, |w, cx| w.press("escape", cx));
    assert!(!dialog_open(cx, window), "Escape closes the modal");
}
