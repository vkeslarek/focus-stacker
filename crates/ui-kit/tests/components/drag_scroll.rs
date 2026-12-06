//! `DragAutoScroll`: a drag near the edge of a scrolling container scrolls it, faster the closer
//! to the edge, and a drag away from the edges does not.

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext as _, Context, InputEvent as _, InteractiveElement as _, IntoElement,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _,
    Pixels, Point, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, TestSupportExt as _, Window, div, point, px, size,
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
        // Built once, as an owner keeps it: every render attaches a clone.
        let auto_scroll = DragAutoScroll::new(handle);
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
            auto_scroll
                .clone()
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

/// The pointer events of a drag the test controls frame by frame.
struct Pointer;

impl Pointer {
    /// Lets one frame pass: the callbacks the window scheduled for it run, then it is drawn.
    fn frame(window: &mut Window, cx: &mut App) {
        window.simulate_next_frame(cx);
        window.render_frame(cx);
    }

    /// Moves the pointer to `at`, with the left button down when `pressed`.
    fn move_to(window: &mut Window, at: Point<Pixels>, pressed: bool, cx: &mut App) {
        let event = MouseMoveEvent {
            position: at,
            pressed_button: pressed.then_some(MouseButton::Left),
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    }

    /// Presses the left button at `at`.
    fn press(window: &mut Window, at: Point<Pixels>, cx: &mut App) {
        let event = MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    }

    /// Releases the left button at `at`, which drops the drag.
    fn release(window: &mut Window, at: Point<Pixels>, cx: &mut App) {
        let event = MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            modifiers: Modifiers::default(),
            click_count: 1,
        };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    }
}

/// A drag through the middle does not scroll; one held still in the bottom band keeps scrolling
/// frame after frame, and the scrolling stops when the drag is dropped.
#[gpui_kit::test]
fn a_drag_resting_at_the_bottom_edge_keeps_scrolling(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let window = Scene::open(cx, &handle);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("item").bounds().center();
        Pointer::press(window, from, cx);
        for y in [60.0, 100.0] {
            Pointer::move_to(window, point(from.x, px(y)), true, cx);
        }
        for _ in 0..3 {
            Pointer::frame(window, cx);
        }
        assert_eq!(handle.offset().y, px(0.0), "the middle does not scroll");

        // Into the band, then no more moves: only frames pass.
        Pointer::move_to(window, point(from.x, px(195.0)), true, cx);
        let mut offsets = Vec::new();
        for _ in 0..4 {
            Pointer::frame(window, cx);
            offsets.push(handle.offset().y);
        }
        assert!(
            offsets.windows(2).all(|pair| pair[1] < pair[0]),
            "keeps scrolling while resting: {offsets:?}"
        );

        // Dropped: no further scrolling.
        Pointer::release(window, point(from.x, px(195.0)), cx);
        let dropped = handle.offset().y;
        for _ in 0..4 {
            Pointer::frame(window, cx);
        }
        assert_eq!(handle.offset().y, dropped, "stops after the drop");
    })
    .unwrap();
}

/// The scrolling stops when the pointer leaves the band while the drag goes on.
#[gpui_kit::test]
fn a_drag_leaving_the_band_stops_scrolling(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let window = Scene::open(cx, &handle);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("item").bounds().center();
        Pointer::press(window, from, cx);
        Pointer::move_to(window, point(from.x, px(100.0)), true, cx);
        Pointer::move_to(window, point(from.x, px(190.0)), true, cx);
        Pointer::frame(window, cx);
        assert!(handle.offset().y < px(0.0));
        Pointer::move_to(window, point(from.x, px(100.0)), true, cx);
        let left = handle.offset().y;
        for _ in 0..4 {
            Pointer::frame(window, cx);
        }
        assert_eq!(handle.offset().y, left, "stops outside the band");
    })
    .unwrap();
}

/// Several pointer moves inside the band before one frame start one loop, not one each: the
/// frame scrolls by at most the maximum step.
#[gpui_kit::test]
fn moves_in_the_band_scroll_one_step_a_frame(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let window = Scene::open(cx, &handle);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("item").bounds().center();
        Pointer::press(window, from, cx);
        Pointer::move_to(window, point(from.x, px(100.0)), true, cx);
        for y in [190.0, 195.0, 192.0, 196.0, 194.0] {
            Pointer::move_to(window, point(from.x, px(y)), true, cx);
        }
        Pointer::frame(window, cx);
        let distance = -handle.offset().y;
        assert!(distance > px(0.0), "{distance:?}");
        assert!(
            distance <= px(DragAutoScroll::MAXIMUM_STEP),
            "one frame moved {distance:?}"
        );
    })
    .unwrap();
}
