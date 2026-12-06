//! T56: the application window (SCRB-01, MIG-01). Ported from the application view's
//! smoke tests: same names and outcomes, now through `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::component::ActiveTheme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{TestAppContext, px, size};
use stacker_core::api::{Command, ThemeChoice};
use stacker_ui_fixtures::{ShellHarness, SyntheticFolder, TemporaryFolder};
use ui_kit::theme::{Mode, Palette, Tokens};

/// The application window opens headless and shows the browser screen.
#[gpui_kit::test]
fn application_window_opens_headless(cx: &mut TestAppContext) {
    let (window, _shell) = ShellHarness::open(cx, std::path::Path::new("."));
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.find("browser-screen").visible());
    });
}

/// The window's minimum size is 1024 by 700 pixels.
#[test]
fn window_minimum_size_is_1024_by_700() {
    assert_eq!(
        stacker_ui::ApplicationWindow::options().window_min_size,
        Some(size(px(1024.), px(700.)))
    );
}

/// The shell mounts the toolbar, the browser tiles, the group sections and the status bar.
#[gpui_kit::test]
fn application_view_mounts_toolbar_browser_and_groups(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("app_smoke");
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::group_items(cx, &shell, 0, 1);
    let group = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0].0;
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("group-automatically").is_some(), "toolbar");
        assert!(window.try_find(("item", 2u32)).is_some(), "browser tile");
        assert!(window.try_find(("group", group)).is_some(), "group section");
        assert!(window.try_find("status").is_some(), "status bar");
    });
}

/// At the minimum size every toolbar button is drawn inside the window and the long path gives way.
#[gpui_kit::test]
fn window_minimum_size_keeps_toolbar_buttons(cx: &mut TestAppContext) {
    // A deep folder makes the path as long as it can be.
    let mut folder = TemporaryFolder::create("ui_min_size");
    for part in ["a_long_folder_name_for_the_path"; 5] {
        folder = folder.join(part);
    }
    std::fs::create_dir_all(&folder).unwrap();
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::group_items(cx, &shell, 0, 1);
    let group = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];
    ShellHarness::command(
        cx,
        &shell,
        Command::SetGroupChecked {
            group,
            checked: true,
        },
    )
    .unwrap();

    // Every button is drawn inside the 1024 px window; the path gave way.
    ShellHarness::with_window(cx, window, |window, _| {
        for id in [
            "up",
            "open-folder",
            "group-automatically",
            "focus-stacking",
            "preferences",
        ] {
            let bounds = window.find(id).bounds();
            assert!(bounds.size.width > px(0.0), "{id} has width");
            assert!(bounds.origin.x >= px(0.0), "{id} starts inside the window");
            assert!(
                bounds.origin.x + bounds.size.width <= px(1024.0),
                "{id} ends inside the window: {bounds:?}"
            );
        }
    });
}

/// Setting the light theme applies the light palette and keeps the screen's content.
#[gpui_kit::test]
fn light_theme_applies_light_palette(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("ui_light");
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::with_window(cx, window, |_, cx| {
        assert_eq!(Tokens::active(cx).mode, Mode::Dark);
        assert_eq!(cx.theme().background, Palette::dark().background);
    });

    ShellHarness::command(cx, &shell, Command::SetTheme(ThemeChoice::Light))
        .expect("the theme changes");
    ShellHarness::with_window(cx, window, |window, cx| {
        assert_eq!(Tokens::active(cx).mode, Mode::Light);
        assert_eq!(cx.theme().background, Palette::light().background);
        // The screen redrew in the new variant and kept its content.
        assert!(window.try_find("toolbar").is_some());
        assert!(window.try_find(("item", 0u32)).is_some());
    });
    assert_eq!(
        shell.read_with(cx, |application_shell, _| application_shell.drawn_mode()),
        Mode::Light
    );
}
