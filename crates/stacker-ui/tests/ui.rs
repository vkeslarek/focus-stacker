//! T56: the application window (SCRB-01, MIG-01). Ported from the app view's
//! smoke tests: same names and outcomes, now through `AppShell`.
#![cfg(feature = "fixtures")]

mod widget_support;

use gpui_kit::component::ActiveTheme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{TestAppContext, px, size};
use stacker_core::api::{Command, ThemeChoice};
use ui_kit::theme::{ActiveTokens, Mode, Palette};
use widget_support::{command, group_items, open_shell, settle, thumbs_ready, with_window};

#[gpui_kit::test]
fn app_window_opens_headless(cx: &mut TestAppContext) {
    let (window, _shell) = open_shell(cx, std::path::Path::new("."));
    with_window(cx, window, |w, _| {
        assert!(w.find("browser-screen").visible());
    });
}

#[test]
fn window_minimum_size_is_1024_by_700() {
    assert_eq!(
        stacker_ui::window_options().window_min_size,
        Some(size(px(1024.), px(700.)))
    );
}

#[gpui_kit::test]
fn app_view_mounts_toolbar_browser_and_groups(cx: &mut TestAppContext) {
    let dir = widget_support::temp_dir("app_smoke");
    widget_support::bracket(&dir, "f", 3, 1_000);
    let (window, shell) = open_shell(cx, &dir);
    group_items(cx, &shell, 0, 1);
    let group = widget_support::group_ids(&widget_support::browser_view(cx, &shell))[0].0;
    with_window(cx, window, |w, _| {
        assert!(w.try_find("group-automatically").is_some(), "toolbar");
        assert!(w.try_find(("item", 2u32)).is_some(), "browser tile");
        assert!(w.try_find(("group", group)).is_some(), "group section");
        assert!(w.try_find("status").is_some(), "status bar");
    });
}

#[gpui_kit::test]
fn window_minimum_size_keeps_toolbar_buttons(cx: &mut TestAppContext) {
    // A deep folder makes the path as long as it can be.
    let mut dir = widget_support::temp_dir("ui_min_size");
    for part in ["a_long_folder_name_for_the_path"; 5] {
        dir = dir.join(part);
    }
    std::fs::create_dir_all(&dir).unwrap();
    widget_support::bracket(&dir, "f", 3, 1_000);
    let (window, shell) = open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));
    group_items(cx, &shell, 0, 1);
    let group = widget_support::group_ids(&widget_support::browser_view(cx, &shell))[0];
    command(
        cx,
        &shell,
        Command::SetGroupChecked {
            group,
            checked: true,
        },
    )
    .unwrap();

    // Every button is drawn inside the 1024 px window; the path gave way.
    with_window(cx, window, |w, _| {
        for id in [
            "up",
            "open-folder",
            "group-automatically",
            "focus-stacking",
            "preferences",
        ] {
            let bounds = w.find(id).bounds();
            assert!(bounds.size.width > px(0.0), "{id} has width");
            assert!(bounds.origin.x >= px(0.0), "{id} starts inside the window");
            assert!(
                bounds.origin.x + bounds.size.width <= px(1024.0),
                "{id} ends inside the window: {bounds:?}"
            );
        }
    });
}

#[gpui_kit::test]
fn light_theme_applies_light_palette(cx: &mut TestAppContext) {
    let dir = widget_support::temp_dir("ui_light");
    widget_support::bracket(&dir, "f", 3, 1_000);
    let (window, shell) = open_shell(cx, &dir);
    with_window(cx, window, |_, cx| {
        assert_eq!(cx.tokens().mode, Mode::Dark);
        assert_eq!(cx.theme().background, Palette::dark().bg);
    });

    command(cx, &shell, Command::SetTheme(ThemeChoice::Light)).expect("the theme changes");
    with_window(cx, window, |w, cx| {
        assert_eq!(cx.tokens().mode, Mode::Light);
        assert_eq!(cx.theme().background, Palette::light().bg);
        // The screen redrew in the new variant and kept its content.
        assert!(w.try_find("toolbar").is_some());
        assert!(w.try_find(("item", 0u32)).is_some());
    });
    assert_eq!(shell.read_with(cx, |s, _| s.drawn_mode()), Mode::Light);
}
