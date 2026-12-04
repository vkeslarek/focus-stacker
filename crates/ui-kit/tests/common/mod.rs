//! Shared helpers of the kit's headless tests.
#![allow(dead_code)]

use gpui_kit::{
    App, Bounds, Entity, Pixels, Point, Render, Size, TestAppContext, Window, WindowBounds,
    WindowOptions,
};

/// Opens a headless window of `size` around the view `build` returns.
pub fn open_window<V: Render>(
    cx: &mut TestAppContext,
    size: Size<Pixels>,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (gpui_kit::AnyWindowHandle, Entity<V>) {
    cx.update(|cx| {
        let (window, content) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size,
                })),
                ..Default::default()
            },
            cx,
            build,
        )
        .expect("open test window");
        (window, content)
    })
}
