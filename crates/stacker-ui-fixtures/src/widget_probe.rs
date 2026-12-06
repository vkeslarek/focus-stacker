//! The dark-themed headless window the widget tests draw one element into.

use gpui_kit::{AnyElement, AnyWindowHandle, Context, Entity, TestAppContext, Window, px, size};
use ui_kit::theme::Mode;
use ui_kit_fixtures::{Probe, ProbeWindow};

/// Opens the headless windows of the widget tests.
pub struct WidgetProbe;

impl WidgetProbe {
    /// Opens a dark-themed headless window of `width` x `height` drawing `build`.
    pub fn open(
        cx: &mut TestAppContext,
        width: f32,
        height: f32,
        build: impl Fn(&mut Window, &mut Context<Probe>) -> AnyElement + 'static,
    ) -> (AnyWindowHandle, Entity<Probe>) {
        cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
        ProbeWindow::open_probe(cx, size(px(width), px(height)), build)
    }
}
