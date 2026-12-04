use gpui_kit::TestSupportExt;
use gpui_kit::{Context, IntoElement, Render, Styled, Window, div, prelude::*};

/// The root view of the application window.
pub struct AppView;

impl Render for AppView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("app-root").test_support().size_full()
    }
}
