use gpui_kit::{AppContext, Bounds, Point, WindowBounds, px, size};
use stacker_core::api::ThemeChoice;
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
/// home directory.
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
    positional
        .into_iter()
        .next()
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `--window-size WxH`, for pictures.
fn window_size() -> Option<(f32, f32)> {
    let value = flag("--window-size")?;
    let (w, h) = value.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn main() {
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
