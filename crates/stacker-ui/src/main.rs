use gpui_kit::AppContext;
use stacker_ui::views::app::AppView;

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(stacker_ui::window_options(), cx, |_, cx| {
            cx.new(|_| AppView)
        })
        .expect("failed to open window");
    });
}
