use gpui_kit::AppContext;
use stacker_ui::views::app::AppView;
use std::path::PathBuf;

/// The first command-line argument, else the home directory.
fn start_dir() -> PathBuf {
    std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn main() {
    let start = start_dir();
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(stacker_ui::window_options(), cx, move |_, cx| {
            cx.new(|cx| AppView::new(&start, cx))
        })
        .expect("failed to open window");
    });
}
