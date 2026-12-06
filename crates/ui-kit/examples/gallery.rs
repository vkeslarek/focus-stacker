//! The component gallery: every component of the kit in every state, in both
//! themes. Run it with `cargo run -p ui-kit --example gallery`; the switch in
//! the header turns the light theme on and off. `--size WxH` sets the window
//! size, for the running pictures.

#[path = "gallery/catalogue.rs"]
mod catalogue;

use gpui_kit::{AppContext as _, Bounds, Point, WindowBounds, WindowOptions, px, size};
use ui_kit::theme::Mode;

/// The window size asked for with `--size WxH`.
fn asked_size() -> Option<(f32, f32)> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == "--size")?;
    let (w, h) = args.get(at + 1)?.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn main() {
    let options = match asked_size() {
        Some((w, h)) => WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(w), px(h)),
            })),
            ..Default::default()
        },
        None => Default::default(),
    };
    gpui_kit::application().run(|cx| {
        ui_kit::Theme::install(cx, Mode::Dark);
        gpui_kit::open_window(options, cx, |_, cx| {
            cx.new(|cx| catalogue::Gallery::new(Mode::Dark, cx))
        })
        .expect("open the gallery window");
    });
}
