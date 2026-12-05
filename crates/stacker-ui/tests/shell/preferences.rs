//! T65: the empty Preferences modal (SCRB-01, Browser AC 17, AD-016).

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_ui_fixtures::{ProbeWindow, ShellHarness, SyntheticFolder, TemporaryFolder};

/// Reads the Preferences dialog of a shell window.
struct PreferencesDialog;

impl PreferencesDialog {
    /// Whether the dialog is open in `window`.
    fn is_open(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) -> bool {
        ShellHarness::with_window(cx, window, |window, _| {
            window.try_find("preferences-dialog").is_some()
        })
    }
}

/// The Preferences modal opens titled and empty, and Close and Escape each close it.
#[gpui_kit::test]
fn preferences_opens_empty_modal_and_closes(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("prefs_modal");
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    assert!(
        !PreferencesDialog::is_open(cx, window),
        "closed until asked"
    );

    // The toolbar button opens it, titled and with nothing else but Close.
    ShellHarness::with_window(cx, window, |window, cx| window.click("preferences", cx));
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("preferences-dialog").is_some());
        assert_eq!(
            window.find("preferences-title").label(),
            Some("Preferences")
        );
        assert_eq!(window.find("preferences-close").label(), Some("Close"));
        assert!(
            window
                .try_find(ProbeWindow::at_element("preferences-dialog", "body"))
                .is_none(),
            "the modal has no settings yet"
        );
    });

    // Close closes it.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("preferences-close", cx)
    });
    assert!(
        !PreferencesDialog::is_open(cx, window),
        "Close closes the modal"
    );

    // Escape closes it too.
    ShellHarness::with_window(cx, window, |window, cx| window.click("preferences", cx));
    assert!(PreferencesDialog::is_open(cx, window));
    ShellHarness::with_window(cx, window, |window, cx| window.press("escape", cx));
    assert!(
        !PreferencesDialog::is_open(cx, window),
        "Escape closes the modal"
    );
}
