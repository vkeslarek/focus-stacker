//! T45: the shell installs the dark theme and `SetTheme` redraws every window
//! (Design system AC 2 and 8).

use gpui_kit::component::ActiveTheme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, Point, TestAppContext, WindowBounds,
    WindowOptions, px, size,
};
use stacker_core::api::{Command, ThemeChoice};
use stacker_ui::app::{AppShell, install};
use ui_kit::theme::{ActiveTokens, Mode, Palette};

fn open_shell(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppShell>) {
    cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1024.), px(700.)),
            })),
            ..stacker_ui::window_options()
        };
        let mut shell = None;
        let (window, _) = gpui_kit::open_window(options, cx, |_, cx| {
            let entity = cx.new(|cx| AppShell::new(std::path::Path::new("."), cx));
            shell = Some(entity.clone());
            entity
        })
        .expect("open headless window");
        (window, shell.unwrap())
    })
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, w, cx| w.render_frame(cx))
        .unwrap();
}

#[gpui_kit::test]
fn app_starts_in_dark_theme(cx: &mut TestAppContext) {
    cx.update(install);
    let (window, shell) = open_shell(cx);
    draw(cx, window);
    cx.update(|cx| {
        assert_eq!(cx.tokens().mode, Mode::Dark);
        assert_eq!(cx.theme().background, Palette::dark().bg);
    });
    assert_eq!(shell.read_with(cx, |s, _| s.drawn_mode()), Mode::Dark);
}

#[gpui_kit::test]
fn set_theme_redraws_open_windows(cx: &mut TestAppContext) {
    cx.update(install);
    let (first, shell) = open_shell(cx);
    let (second, other) = open_shell(cx);
    draw(cx, first);
    draw(cx, second);

    let handle = shell.read_with(cx, |s, _| s.handle().clone());
    handle.update(cx, |h, cx| {
        h.dispatch(Command::SetTheme(ThemeChoice::Light), cx)
            .expect("the theme changes");
    });
    draw(cx, first);
    draw(cx, second);
    cx.update(|cx| {
        assert_eq!(cx.tokens().mode, Mode::Light);
        assert_eq!(cx.theme().background, Palette::light().bg);
    });
    assert_eq!(shell.read_with(cx, |s, _| s.drawn_mode()), Mode::Light);
    assert_eq!(other.read_with(cx, |s, _| s.drawn_mode()), Mode::Light);

    handle.update(cx, |h, cx| {
        h.dispatch(Command::SetTheme(ThemeChoice::Dark), cx)
            .unwrap();
    });
    draw(cx, first);
    draw(cx, second);
    assert_eq!(shell.read_with(cx, |s, _| s.drawn_mode()), Mode::Dark);
    assert_eq!(other.read_with(cx, |s, _| s.drawn_mode()), Mode::Dark);
}
