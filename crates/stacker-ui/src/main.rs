//! The `focus-stacker` binary: the command line (`--version`, `--licenses`, `--theme`,
//! `--window-size`, the start folder) and the start of the application window.

#![deny(missing_docs)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use gpui_kit::{AppContext, Bounds, Point, WindowBounds, px, size};
use stacker_core::api::{Os, ThemeChoice};
use stacker_ui::application::ApplicationShell;
use std::path::PathBuf;

#[cfg(windows)]
mod console;

/// The command line of the application: its flags, its start folder and where the CLI prints.
struct Launch;

impl Launch {
    /// The value after the flag `name`.
    fn flag(name: &str) -> Option<String> {
        let arguments: Vec<String> = std::env::args().collect();
        arguments
            .iter()
            .position(|argument| argument == name)
            .and_then(|position| arguments.get(position + 1).cloned())
    }

    /// The first command-line argument that is not a flag or its value, else the
    /// home directory (`USERPROFILE` on Windows, `HOME` on Linux).
    fn start_folder() -> PathBuf {
        let arguments: Vec<_> = std::env::args_os().skip(1).collect();
        let mut positional = Vec::new();
        let mut skip = false;
        for argument in arguments {
            if skip {
                skip = false;
            } else if argument == "--window-size" || argument == "--theme" {
                skip = true;
            } else {
                positional.push(argument);
            }
        }
        Os::current().start_folder(
            positional.into_iter().next().map(PathBuf::from),
            &|variable| std::env::var(variable).ok(),
        )
    }

    /// Where the CLI prints. A GUI-subsystem process has no console of its own, so
    /// on Windows it attaches to the parent's (PKG-26); when output is redirected
    /// the inherited handle is used as it is.
    fn cli_output() -> Box<dyn std::io::Write> {
        #[cfg(windows)]
        {
            console::WindowsConsole::output()
        }
        #[cfg(not(windows))]
        {
            Box::new(std::io::stdout())
        }
    }

    /// `--window-size WxH`, for pictures.
    fn window_size() -> Option<(f32, f32)> {
        let value = Self::flag("--window-size")?;
        let (width, height) = value.split_once('x')?;
        Some((width.parse().ok()?, height.parse().ok()?))
    }
}

/// Answers `--version` and `--licenses` on the command line, or else opens the application window
/// on the start folder.
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if matches!(
        arguments.first().map(String::as_str),
        Some("--version" | "--licenses")
    ) && let Some(code) =
        stacker_ui::cli::CommandLine::run(&arguments, &mut Launch::cli_output())
    {
        std::process::exit(code);
    }
    let start = Launch::start_folder();
    let light = Launch::flag("--theme").is_some_and(|theme| theme == "light");
    gpui_kit::application().run(move |cx| {
        ApplicationShell::install(cx);
        if light {
            ApplicationShell::apply_theme(ThemeChoice::Light, cx);
        }
        let mut options = stacker_ui::ApplicationWindow::options();
        if let Some((width, height)) = Launch::window_size() {
            options.window_bounds = Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(width), px(height)),
            }));
        }
        let opened = gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|cx| ApplicationShell::new(&start, cx))
        });
        if let Err(error) = opened {
            eprintln!("cannot open the application window: {error}");
            cx.quit();
        }
    });
}
