use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Point, TestAppContext, WindowBounds, WindowOptions, base::Root, px, size,
};
mod common;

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
        let (window, _view) = gpui_kit::open_window(options, cx, |_, cx| {
            cx.new(|cx| AppView::new(std::path::Path::new("."), cx))
        })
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

#[gpui_kit::test]
fn app_view_mounts_toolbar_browser_and_groups(cx: &mut TestAppContext) {
    let dir = common::temp_dir("app_smoke");
    common::bracket(&dir, "f", 3, 1_000);
    cx.update(gpui_kit::init);
    let (window, view) = cx.update(|cx| {
        let dir = dir.clone();
        gpui_kit::open_window(stacker_ui::window_options(), cx, move |_, cx| {
            cx.new(|cx| AppView::new(&dir, cx))
        })
        .expect("open headless window")
    });
    let bridge = view.read_with(cx, |app, _| app.bridge().clone());
    bridge.update(cx, |b, cx| {
        b.edit(
            stacker_core::library::EditOp::CreateGroup {
                items: vec![
                    stacker_core::library::ItemId(0),
                    stacker_core::library::ItemId(1),
                ],
            },
            cx,
        )
        .unwrap();
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("group-automatically").is_some(), "toolbar");
        assert!(w.try_find(("item", 2u32)).is_some(), "browser tile");
        assert!(w.try_find("new-group-from-selection").is_some(), "actions");
        let group = bridge.read(cx).library().groups()[0].id.0;
        assert!(w.try_find(("group", group)).is_some(), "group section");
    })
    .unwrap();
}
