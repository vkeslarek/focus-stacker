//! T65: the empty Preferences modal (SCRB-01, Browser AC 17, AD-016).

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_ui_fixtures::{ProbeWindow, ShellHarness, SyntheticFolder, TemporaryFolder};

fn dialog_open(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> bool {
    ShellHarness::with_window(cx, window, |w, _| {
        w.try_find("preferences-dialog").is_some()
    })
}

#[gpui_kit::test]
fn preferences_opens_empty_modal_and_closes(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("prefs_modal");
    SyntheticFolder::write_bracket(&dir, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    assert!(!dialog_open(cx, window), "closed until asked");

    // The toolbar button opens it, titled and with nothing else but Close.
    ShellHarness::with_window(cx, window, |w, cx| w.click("preferences", cx));
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("preferences-dialog").is_some());
        assert_eq!(w.find("preferences-title").label(), Some("Preferences"));
        assert_eq!(w.find("preferences-close").label(), Some("Close"));
        assert!(
            w.try_find(ProbeWindow::at_element("preferences-dialog", "body"))
                .is_none(),
            "the modal has no settings yet"
        );
    });

    // Close closes it.
    ShellHarness::with_window(cx, window, |w, cx| w.click("preferences-close", cx));
    assert!(!dialog_open(cx, window), "Close closes the modal");

    // Escape closes it too.
    ShellHarness::with_window(cx, window, |w, cx| w.click("preferences", cx));
    assert!(dialog_open(cx, window));
    ShellHarness::with_window(cx, window, |w, cx| w.press("escape", cx));
    assert!(!dialog_open(cx, window), "Escape closes the modal");
}
