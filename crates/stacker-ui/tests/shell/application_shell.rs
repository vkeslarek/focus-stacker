//! T45: the shell installs the dark theme and `SetTheme` redraws every window
//! (Design system AC 2 and 8).

use gpui_kit::TestAppContext;
use gpui_kit::component::ActiveTheme;
use stacker_core::api::{Command, ThemeChoice};
use stacker_ui::application::ApplicationShell;
use stacker_ui_fixtures::ShellHarness;
use ui_kit::theme::{Mode, Palette, Tokens};

/// The shell installs the dark theme and draws in it.
#[gpui_kit::test]
fn application_starts_in_dark_theme(cx: &mut TestAppContext) {
    cx.update(ApplicationShell::install);
    let (window, shell) = ShellHarness::open_on_working_folder(cx);
    ShellHarness::draw(cx, window);
    cx.update(|cx| {
        assert_eq!(Tokens::active(cx).mode, Mode::Dark);
        assert_eq!(cx.theme().background, Palette::dark().background);
    });
    assert_eq!(
        shell.read_with(cx, |application_shell, _| application_shell.drawn_mode()),
        Mode::Dark
    );
}

/// Setting the theme redraws every open window in the new variant.
#[gpui_kit::test]
fn set_theme_redraws_open_windows(cx: &mut TestAppContext) {
    cx.update(ApplicationShell::install);
    let (first, shell) = ShellHarness::open_on_working_folder(cx);
    let (second, other) = ShellHarness::open_on_working_folder(cx);
    ShellHarness::draw(cx, first);
    ShellHarness::draw(cx, second);

    let handle = shell.read_with(cx, |application_shell, _| {
        application_shell.handle().clone()
    });
    handle.update(cx, |core_handle, cx| {
        core_handle
            .dispatch(Command::SetTheme(ThemeChoice::Light), cx)
            .expect("the theme changes");
    });
    ShellHarness::draw(cx, first);
    ShellHarness::draw(cx, second);
    cx.update(|cx| {
        assert_eq!(Tokens::active(cx).mode, Mode::Light);
        assert_eq!(cx.theme().background, Palette::light().background);
    });
    assert_eq!(
        shell.read_with(cx, |application_shell, _| application_shell.drawn_mode()),
        Mode::Light
    );
    assert_eq!(
        other.read_with(cx, |application_shell, _| application_shell.drawn_mode()),
        Mode::Light
    );

    handle.update(cx, |core_handle, cx| {
        core_handle
            .dispatch(Command::SetTheme(ThemeChoice::Dark), cx)
            .unwrap();
    });
    ShellHarness::draw(cx, first);
    ShellHarness::draw(cx, second);
    assert_eq!(
        shell.read_with(cx, |application_shell, _| application_shell.drawn_mode()),
        Mode::Dark
    );
    assert_eq!(
        other.read_with(cx, |application_shell, _| application_shell.drawn_mode()),
        Mode::Dark
    );
}
