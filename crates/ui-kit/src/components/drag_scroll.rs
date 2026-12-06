//! `DragAutoScroll`: scrolls a container while something is dragged near its top or bottom edge.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, DragMoveEvent, Pixels, ScrollHandle, StatefulInteractiveElement, Window, point, px,
};

/// The scrolling behaviour of a container during a drag.
///
/// Props: the container's [`ScrollHandle`]. While the pointer of a drag of `T` is inside the
/// band at the top or bottom edge of the container, the container scrolls on every frame, even
/// while the pointer rests: the closer to the edge, the more it scrolls, up to
/// [`DragAutoScroll::MAXIMUM_STEP`] pixels a frame. It stops when the pointer leaves the band,
/// when the drag ends or is dropped, and when the content reaches its end.
#[derive(Clone)]
pub struct DragAutoScroll {
    /// The scroll position of the container this behaviour moves.
    handle: ScrollHandle,
    /// The bounds of the container, as of the last drag move.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Whether the frame loop is running, so a drag move starts only one.
    running: Rc<Cell<bool>>,
}

impl DragAutoScroll {
    /// The height of the band at each edge in which a drag scrolls the container, in pixels.
    pub const EDGE_BAND: f32 = 48.0;
    /// The most the container scrolls in one frame, at the very edge, in pixels.
    pub const MAXIMUM_STEP: f32 = 24.0;

    /// The behaviour for the container tracked by `handle`. Keep it across renders and attach
    /// clones of it: a new one each render would start one frame loop per instance and the
    /// speed would multiply.
    pub fn new(handle: &ScrollHandle) -> Self {
        Self {
            handle: handle.clone(),
            bounds: Rc::default(),
            running: Rc::default(),
        }
    }

    /// How far to scroll for a pointer at `pointer` in a container spanning `top` to `bottom`:
    /// negative scrolls up, positive scrolls down, zero is outside both bands.
    pub fn step(pointer: Pixels, top: Pixels, bottom: Pixels) -> Pixels {
        let band = px(Self::EDGE_BAND);
        let from_top = pointer - top;
        let from_bottom = bottom - pointer;
        if from_top < band {
            -Self::step_at_depth((band - from_top) / band)
        } else if from_bottom < band {
            Self::step_at_depth((band - from_bottom) / band)
        } else {
            px(0.0)
        }
    }

    /// The step for a pointer `depth` (0.0 at the band's inner edge, 1.0 at the edge of the
    /// container; more when the pointer is past it) into a band.
    fn step_at_depth(depth: f32) -> Pixels {
        px(Self::MAXIMUM_STEP * depth.clamp(0.0, 1.0))
    }

    /// Scrolls the container by `step` pixels, kept within the content; false when it did not move
    /// because the content ended.
    pub fn scroll_by(&self, step: Pixels) -> bool {
        let mut offset = self.handle.offset();
        let lowest = -self.handle.max_offset().y;
        let moved = (offset.y - step).clamp(lowest, px(0.0));
        let changed = moved != offset.y;
        offset.y = moved;
        self.handle.set_offset(point(offset.x, offset.y));
        changed
    }

    /// Runs one frame of the loop: scrolls by the step of the pointer and asks for the next frame,
    /// or stops when the drag ended, the pointer left the band or the content ended.
    fn frame(&self, window: &mut Window, cx: &mut App) {
        let bounds = self.bounds.get();
        let step = Self::step(
            window.mouse_position().y,
            bounds.origin.y,
            bounds.origin.y + bounds.size.height,
        );
        if !cx.has_active_drag() || step == px(0.0) || !self.scroll_by(step) {
            self.running.set(false);
            return;
        }
        window.refresh();
        self.schedule(window);
    }

    /// Asks for the next frame, which runs [`DragAutoScroll::frame`].
    fn schedule(&self, window: &mut Window) {
        let next = self.clone();
        window.on_next_frame(move |window, cx| next.frame(window, cx));
    }

    /// `container` tracking the scroll handle and scrolling while a drag of `T` is near an edge.
    pub fn attach<T: 'static, E: StatefulInteractiveElement>(self, container: E) -> E {
        container.track_scroll(&self.handle).on_drag_move::<T>(
            move |event: &DragMoveEvent<T>, window: &mut Window, _: &mut App| {
                self.bounds.set(event.bounds);
                if !self.running.replace(true) {
                    self.schedule(window);
                }
            },
        )
    }
}
