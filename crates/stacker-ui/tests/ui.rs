use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Point, TestAppContext, WindowBounds, WindowOptions, base::Root, px, size,
};
use stacker_ui::views::app::AppView;

#[gpui_kit::test]
fn app_window_opens_headless(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let handle = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1024.), px(700.)),
            })),
            ..stacker_ui::window_options()
        };
        let (window, _view) = gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| AppView))
            .expect("open headless window");
        window.downcast::<Root>().expect("Root window")
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("app-root").visible());
    })
    .unwrap();
}

#[test]
fn window_minimum_size_is_1024_by_700() {
    assert_eq!(
        stacker_ui::window_options().window_min_size,
        Some(size(px(1024.), px(700.)))
    );
}
