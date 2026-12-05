//! The headless windows the component tests draw into, and the element ids they look up.

use gpui_kit::{
    App, Bounds, ElementId, Entity, Pixels, Point, Render, SharedString, Size, TestAppContext,
    Window, WindowBounds, WindowOptions,
};

/// The closure a [`Probe`] draws on every frame.
type Build = dyn Fn(&mut Window, &mut gpui_kit::Context<Probe>) -> gpui_kit::AnyElement;

/// A view that draws whatever its closure builds, so a test can render one component in each
/// state without a view type of its own.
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

/// Opens headless windows for the component tests and builds the element ids they look up.
pub struct ProbeWindow;

impl ProbeWindow {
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

    /// Opens a headless window of `size` that draws `build` on every frame.
    pub fn open_probe(
        cx: &mut TestAppContext,
        size: Size<Pixels>,
        build: impl Fn(&mut Window, &mut gpui_kit::Context<Probe>) -> gpui_kit::AnyElement + 'static,
    ) -> (gpui_kit::AnyWindowHandle, Entity<Probe>) {
        use gpui_kit::AppContext as _;
        Self::open_window(cx, size, move |_, cx| cx.new(|_| Probe(Box::new(build))))
    }

    /// The id of the part `name` of the element `root`.
    pub fn at(root: &'static str, name: &'static str) -> ElementId {
        (ElementId::from(root), name).into()
    }

    /// The id of the part `name` of any element `root`, such as a nested `("group", 1)` id.
    pub fn at_element(root: impl Into<ElementId>, name: &'static str) -> ElementId {
        (root.into(), name).into()
    }

    /// The id of the part `name` of the element `root`, where `name` is built at run time.
    pub fn at_text(root: &'static str, name: &str) -> ElementId {
        (ElementId::from(root), name.to_string()).into()
    }

    /// The id of the part `name` of the element `root`, where `name` is any shared string.
    pub fn at_shared(root: &'static str, name: impl Into<SharedString>) -> ElementId {
        (ElementId::from(root), name.into()).into()
    }
}
