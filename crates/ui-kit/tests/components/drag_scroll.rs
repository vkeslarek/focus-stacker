//! `DragAutoScroll`: a drag near the edge of a scrolling container scrolls it, faster the closer
//! to the edge, and a drag away from the edges does not.

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    TestSupportExt as _, Window, div, point, px, size,
};
use ui_kit::DragAutoScroll;
use ui_kit::theme::Mode;
use ui_kit_fixtures::ProbeWindow;

/// What the test drags.
struct Payload;

/// The empty ghost that follows the pointer.
struct Ghost;

impl Render for Ghost {
    /// An empty element.
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A container 200 px high holding a draggable item and 1000 px of content.
struct Scene;

impl Scene {
    /// Opens the scene around `handle`.
    fn open(cx: &mut TestAppContext, handle: &ScrollHandle) -> gpui_kit::AnyWindowHandle {
        cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
        let handle = handle.clone();
        let (window, _) = ProbeWindow::open_probe(cx, size(px(400.0), px(400.0)), move |_, _| {
            let list = div()
                .id("list")
                .test_support()
                .h(px(200.0))
                .overflow_y_scroll()
                .child(
                    div()
                        .id("item")
                        .test_support()
                        .h(px(40.0))
                        .on_drag(Payload, |_, _, _, cx| cx.new(|_| Ghost)),
                )
                .child(div().h(px(1000.0)));
            DragAutoScroll::new(&handle)
                .attach::<Payload, _>(list)
                .into_any_element()
        });
        window
    }
}

/// The step is zero away from the edges, grows toward each edge and has the sign of the edge.
#[test]
fn step_grows_toward_the_edge() {
    let (top, bottom) = (px(0.0), px(200.0));
    assert_eq!(DragAutoScroll::step(px(100.0), top, bottom), px(0.0));
    let first_step = DragAutoScroll::step(px(170.0), top, bottom);
    let second_step = DragAutoScroll::step(px(195.0), top, bottom);
    assert!(
        first_step > px(0.0) && second_step > first_step,
        "{first_step:?} then {second_step:?}"
    );
    assert!(DragAutoScroll::step(px(5.0), top, bottom) < px(0.0));
    assert_eq!(
        DragAutoScroll::step(px(400.0), top, bottom),
        px(DragAutoScroll::MAXIMUM_STEP)
    );
}

/// A drag that ends inside the bottom band scrolls the container down; one that ends in the
/// middle leaves it where it is.
#[gpui_kit::test]
fn dragging_to_the_bottom_edge_scrolls_the_list(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let window = Scene::open(cx, &handle);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let item = window.find("item").bounds();
        let from = item.center();
        window.drag(from, point(from.x, px(100.0)), cx);
        assert_eq!(handle.offset().y, px(0.0), "the middle does not scroll");
        window.drag(from, point(from.x, px(195.0)), cx);
        assert!(handle.offset().y < px(0.0), "{:?}", handle.offset());
    })
    .unwrap();
}
