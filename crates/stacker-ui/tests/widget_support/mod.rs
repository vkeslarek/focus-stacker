//! Shared helpers of the widget tests: a headless window around a built
//! element and a `Dispatch` that records the commands it receives.
#![allow(dead_code)]

use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, Point, Render, TestAppContext,
    Window, WindowBounds, WindowOptions, px, size,
};
use stacker_core::api::Command;
use stacker_ui::dispatch::Dispatch;
use std::cell::RefCell;
use std::rc::Rc;
use ui_kit::theme::Mode;

type Build = dyn Fn(&mut Window, &mut Context<Probe>) -> AnyElement;

/// A view that draws whatever its closure builds on every frame.
pub struct Probe(Box<Build>);

impl Render for Probe {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        (self.0)(window, cx)
    }
}

/// Opens a dark-themed headless window of `width` x `height` drawing `build`.
pub fn open_probe(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
    build: impl Fn(&mut Window, &mut Context<Probe>) -> AnyElement + 'static,
) -> (gpui_kit::AnyWindowHandle, Entity<Probe>) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(width), px(height)),
                })),
                ..Default::default()
            },
            cx,
            move |_, cx| cx.new(|_| Probe(Box::new(build))),
        )
        .expect("open test window")
    })
}

/// The commands a widget dispatched, in order.
pub type Log = Rc<RefCell<Vec<Command>>>;

/// A `Dispatch` that appends every command to the returned log.
pub fn recorder() -> (Dispatch, Log) {
    let log: Log = Rc::default();
    let sink = log.clone();
    let dispatch: Dispatch =
        Rc::new(move |command, _: &mut Window, _: &mut App| sink.borrow_mut().push(command));
    (dispatch, log)
}
