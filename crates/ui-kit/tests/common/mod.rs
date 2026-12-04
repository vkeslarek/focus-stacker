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

/// `#RRGGBB` of a colour, ignoring alpha.
pub fn hex(c: gpui_kit::Hsla) -> String {
    let c: gpui_kit::Rgba = c.into();
    let byte = |v: f32| (v * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b))
}

/// A view that draws whatever its closure builds, so a test can render one
/// component in each state without a view type of its own.
type Build = dyn Fn(&mut Window, &mut gpui_kit::Context<Probe>) -> gpui_kit::AnyElement;

pub struct Probe(Box<Build>);

impl Render for Probe {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        (self.0)(window, cx)
    }
}

/// Opens a headless window of `size` that draws `build` on every frame.
pub fn open_probe(
    cx: &mut TestAppContext,
    size: Size<Pixels>,
    build: impl Fn(&mut Window, &mut gpui_kit::Context<Probe>) -> gpui_kit::AnyElement + 'static,
) -> (gpui_kit::AnyWindowHandle, Entity<Probe>) {
    use gpui_kit::AppContext as _;
    open_window(cx, size, move |_, cx| cx.new(|_| Probe(Box::new(build))))
}
