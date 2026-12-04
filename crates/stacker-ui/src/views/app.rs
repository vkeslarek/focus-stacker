use super::browser::BrowserView;
use super::groups::{GroupSection, SelectionActions};
use super::toolbar::Toolbar;
use crate::bridge::CoreBridge;
use gpui_kit::component::{ActiveTheme, v_flex};
use gpui_kit::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div,
};
use std::path::Path;

/// The root view of the application window: toolbar, selection actions,
/// ungrouped items and one section per group, over one `CoreBridge`.
pub struct AppView {
    bridge: Entity<CoreBridge>,
    toolbar: Entity<Toolbar>,
    browser: Entity<BrowserView>,
}

impl AppView {
    /// Opens `start_dir` right away.
    pub fn new(start_dir: &Path, cx: &mut Context<Self>) -> Self {
        let bridge = cx.new(CoreBridge::new);
        bridge.update(cx, |b, cx| {
            let _ = b.open_dir(start_dir, cx);
        });
        Self::from_bridge(bridge, cx)
    }

    /// The views over a bridge that already has its directory open. The
    /// wizard dialog is opened by the toolbar's "Focus stacking" action.
    pub fn from_bridge(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        let toolbar = cx.new(|cx| Toolbar::new(bridge.clone(), cx));
        let browser = cx.new(|cx| BrowserView::new(bridge.clone(), cx));
        AppView {
            bridge,
            toolbar,
            browser,
        }
    }
}

impl AppView {
    pub fn bridge(&self) -> &Entity<CoreBridge> {
        &self.bridge
    }
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups: Vec<_> = self
            .bridge
            .read(cx)
            .library()
            .groups()
            .iter()
            .map(|g| GroupSection::new(self.bridge.clone(), g.id))
            .collect();
        v_flex()
            .id("app-root")
            .test_support()
            .size_full()
            .bg(cx.theme().background)
            .child(self.toolbar.clone())
            .child(SelectionActions::new(self.bridge.clone()))
            .child(
                div()
                    .id("scroll-area")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(self.browser.clone())
                    .children(groups),
            )
    }
}
