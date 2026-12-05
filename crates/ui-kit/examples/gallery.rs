//! The component gallery: every component of the kit in every state, in both
//! themes. Run it with `cargo run -p ui-kit --example gallery`; the switch in
//! the header turns the light theme on and off.

#[path = "gallery/catalogue.rs"]
mod catalogue;

use gpui_kit::AppContext as _;
use ui_kit::theme::Mode;

fn main() {
    gpui_kit::application().run(|cx| {
        ui_kit::init(cx, Mode::Dark);
        gpui_kit::open_window(Default::default(), cx, |_, cx| {
            cx.new(|cx| catalogue::Gallery::new(Mode::Dark, cx))
        })
        .expect("open the gallery window");
    });
}
