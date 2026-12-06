//! The component gallery: every component of the kit in every state, in both
//! themes. Run it with `cargo run -p ui-kit --example gallery`; the switch in
//! the header turns the light theme on and off. `--size WxH` sets the window
//! size, for the running pictures.

#[path = "gallery/catalogue.rs"]
mod catalogue;

use gpui_kit::{AppContext as _, Bounds, Point, WindowBounds, WindowOptions, px, size};
use ui_kit::theme::Mode;

/// The window size asked for on the command line.
struct AskedSize;

impl AskedSize {
    /// The `--size WxH` argument as a width and a height in pixels, if it is there and well formed.
    fn from_arguments() -> Option<(f32, f32)> {
        let arguments: Vec<String> = std::env::args().collect();
        let position = arguments.iter().position(|argument| argument == "--size")?;
        let (width, height) = arguments.get(position + 1)?.split_once('x')?;
        Some((width.parse().ok()?, height.parse().ok()?))
    }
}

/// Opens the gallery window in the dark theme.
fn main() {
    let options = match AskedSize::from_arguments() {
        Some((width, height)) => WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(width), px(height)),
            })),
            ..Default::default()
        },
        None => Default::default(),
    };
    gpui_kit::application().run(|cx| {
        ui_kit::Theme::install(cx, Mode::Dark);
        let opened = gpui_kit::open_window(options, cx, |_, cx| {
            cx.new(|cx| catalogue::Gallery::new(Mode::Dark, cx))
        });
        if let Err(error) = opened {
            eprintln!("cannot open the gallery window: {error}");
            cx.quit();
        }
    });
}
