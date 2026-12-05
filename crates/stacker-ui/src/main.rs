#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use gpui_kit::{AppContext, Bounds, Point, WindowBounds, px, size};
use stacker_core::api::{Os, ThemeChoice, start_dir_for};
use stacker_ui::app::{AppShell, apply_theme, install};
use std::path::PathBuf;

/// The value after `flag`.
fn flag(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

/// The first command-line argument that is not a flag or its value, else the
/// home directory (`USERPROFILE` on Windows, `HOME` on Linux).
fn start_dir() -> PathBuf {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut positional = Vec::new();
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
        } else if arg == "--window-size" || arg == "--theme" {
            skip = true;
        } else {
            positional.push(arg);
        }
    }
    start_dir_for(
        Os::current(),
        positional.into_iter().next().map(PathBuf::from),
        &|k| std::env::var(k).ok(),
    )
}

/// Where the CLI prints. A GUI-subsystem process has no console of its own, so
/// on Windows it attaches to the parent's (PKG-26); when output is redirected
/// the inherited handle is used as it is.
#[cfg(windows)]
fn cli_out() -> Box<dyn std::io::Write> {
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    // SAFETY: plain Win32 calls with no pointers passed in.
    let inherited = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if inherited.is_null() || inherited as isize == -1 {
        // SAFETY: as above; failure just means there is no parent console.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        if let Ok(console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            return Box::new(console);
        }
    }
    Box::new(std::io::stdout())
}

#[cfg(not(windows))]
fn cli_out() -> Box<dyn std::io::Write> {
    Box::new(std::io::stdout())
}

/// `--window-size WxH`, for pictures.
fn window_size() -> Option<(f32, f32)> {
    let value = flag("--window-size")?;
    let (w, h) = value.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(
        args.first().map(String::as_str),
        Some("--version" | "--licenses")
    ) && let Some(code) = stacker_ui::cli::run(&args, &mut cli_out())
    {
        std::process::exit(code);
    }
    let start = start_dir();
    let light = flag("--theme").is_some_and(|t| t == "light");
    gpui_kit::application().run(move |cx| {
        install(cx);
        if light {
            apply_theme(ThemeChoice::Light, cx);
        }
        let mut options = stacker_ui::window_options();
        if let Some((w, h)) = window_size() {
            options.window_bounds = Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(w), px(h)),
            }));
        }
        gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|cx| AppShell::new(&start, cx))
        })
        .expect("failed to open window");
    });
}
