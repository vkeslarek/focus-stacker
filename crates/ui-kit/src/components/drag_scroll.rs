//! `DragAutoScroll`: scrolls a container while something is dragged near its top or bottom edge.

use gpui_kit::{
    App, DragMoveEvent, Pixels, ScrollHandle, StatefulInteractiveElement, Window, point, px,
};

/// The scrolling behaviour of a container during a drag.
///
/// Props: the container's [`ScrollHandle`]. While the pointer of a drag of `T` is inside the
/// band at the top or bottom edge of the container, the container scrolls on every pointer move:
/// the closer to the edge, the more it scrolls, up to [`DragAutoScroll::MAXIMUM_STEP`] pixels.
/// Outside the bands, and when the drag ends, nothing scrolls.
#[derive(Clone)]
pub struct DragAutoScroll {
    /// The scroll position of the container this behaviour moves.
    handle: ScrollHandle,
}

impl DragAutoScroll {
    /// The height of the band at each edge in which a drag scrolls the container, in pixels.
    pub const EDGE_BAND: f32 = 48.0;
    /// The most the container scrolls for one pointer move, at the very edge, in pixels.
    pub const MAXIMUM_STEP: f32 = 24.0;

    /// The behaviour for the container tracked by `handle`.
    pub fn new(handle: &ScrollHandle) -> Self {
        Self {
            handle: handle.clone(),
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

    /// Scrolls the container by `step` pixels, kept within the content.
    pub fn scroll_by(&self, step: Pixels) {
        let mut offset = self.handle.offset();
        let lowest = -self.handle.max_offset().y;
        offset.y = (offset.y - step).clamp(lowest, px(0.0));
        self.handle.set_offset(point(offset.x, offset.y));
    }

    /// `container` tracking the scroll handle and scrolling while a drag of `T` is near an edge.
    pub fn attach<T: 'static, E: StatefulInteractiveElement>(self, container: E) -> E {
        container.track_scroll(&self.handle).on_drag_move::<T>(
            move |event: &DragMoveEvent<T>, window: &mut Window, _: &mut App| {
                let bounds = event.bounds;
                let step = Self::step(
                    event.event.position.y,
                    bounds.origin.y,
                    bounds.origin.y + bounds.size.height,
                );
                if step != px(0.0) {
                    self.scroll_by(step);
                    window.refresh();
                }
            },
        )
    }
}
