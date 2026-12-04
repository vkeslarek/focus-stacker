//! T66: the toolbar (BROW-02, GRP-02, STK-01).

mod common;

use common::{group_ids, members, open_host, settle, temp_dir, thumbs_settled, with_window};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, TestAppContext, TestSupportExt, Window, div,
};
use stacker_core::library::{EditOp, ItemId};
use stacker_ui::bridge::CoreBridge;
use stacker_ui::views::browser::BrowserView;
use stacker_ui::views::groups::{GroupSection, SelectionActions};
use stacker_ui::views::toolbar::Toolbar;
use std::path::Path;

/// A window around the toolbar, the browser and the group sections.
struct Host {
    bridge: Entity<CoreBridge>,
    toolbar: Entity<Toolbar>,
    browser: Entity<BrowserView>,
}

impl Host {
    fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        Host {
            toolbar: cx.new(|cx| Toolbar::new(bridge.clone(), cx)),
            browser: cx.new(|cx| BrowserView::new(bridge.clone(), cx)),
            bridge,
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups: Vec<_> = self
            .bridge
            .read(cx)
            .library()
            .groups()
            .iter()
            .map(|g| GroupSection::new(self.bridge.clone(), g.id))
            .collect();
        div()
            .id("host")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .child(self.toolbar.clone())
            .child(SelectionActions::new(self.bridge.clone()))
            .child(self.browser.clone())
            .children(groups)
    }
}

fn open_app(cx: &mut TestAppContext, dir: &Path) -> (AnyWindowHandle, Entity<CoreBridge>) {
    open_host(cx, dir, Host::new)
}

#[gpui_kit::test]
async fn focus_stacking_button_follows_group_selection(cx: &mut TestAppContext) {
    let dir = temp_dir("toolbar_stack");
    common::bracket(&dir, "f", 3, 1_000);
    let (window, bridge) = open_app(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    bridge.update(cx, |b, cx| {
        b.edit(
            EditOp::CreateGroup {
                items: vec![ItemId(0), ItemId(1)],
            },
            cx,
        )
        .unwrap();
    });
    let group = group_ids(cx, &bridge)[0];

    with_window(cx, window, |w, cx| {
        assert!(w.try_find("focus-stacking").is_none());
        w.click(("group-select", group.0), cx);
        assert!(w.try_find("focus-stacking").is_some());
        w.click(("group-select", group.0), cx);
        assert!(w.try_find("focus-stacking").is_none());
    });
}

#[gpui_kit::test]
async fn regroup_confirmation_dialog_gates_replace(cx: &mut TestAppContext) {
    let dir = temp_dir("toolbar_regroup");
    common::bracket(&dir, "a", 3, 1_000);
    let (window, bridge) = open_app(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    // A manual edit: only item 0 and 1 grouped.
    bridge.update(cx, |b, cx| {
        b.edit(
            EditOp::CreateGroup {
                items: vec![ItemId(0), ItemId(1)],
            },
            cx,
        )
        .unwrap();
    });
    let manual = group_ids(cx, &bridge)[0];

    // Cancel keeps the groups.
    with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    cx.run_until_parked();
    with_window(cx, window, |w, cx| {
        assert!(w.try_find("ok").is_some(), "confirmation dialog is open");
        w.click("cancel", cx);
    });
    cx.run_until_parked();
    assert_eq!(members(cx, &bridge, manual), vec![ItemId(0), ItemId(1)]);
    assert!(!bridge.read_with(cx, |b, _| b.session().grouping_running()));

    // Confirm replaces them: the three identical frames form one group.
    with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    cx.run_until_parked();
    with_window(cx, window, |w, cx| w.click("ok", cx));
    settle(cx, "grouping", |cx| {
        bridge.read_with(cx, |b, _| !b.session().grouping_running())
    });
    let groups = group_ids(cx, &bridge);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        members(cx, &bridge, groups[0]),
        vec![ItemId(0), ItemId(1), ItemId(2)]
    );
}

#[gpui_kit::test]
async fn grouping_progress_is_shown(cx: &mut TestAppContext) {
    let dir = temp_dir("toolbar_progress");
    common::bracket(&dir, "a", 3, 1_000);
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let (window, bridge) = open_app(cx, &dir);
    // Grouping waits for the thumbnails; the pump task has not run yet, so it
    // is still running while the window handles the next clicks.
    with_window(cx, window, |w, cx| {
        assert!(w.try_find("grouping-progress").is_none());
        w.click("group-automatically", cx);
    });
    assert!(bridge.read_with(cx, |b, _| b.session().grouping_running()));
    with_window(cx, window, |w, cx| {
        assert!(w.try_find("grouping-progress").is_some());
        // Another control still responds.
        w.click("subdir-sub", cx);
    });
    assert_eq!(
        bridge.read_with(cx, |b, _| b
            .session()
            .current_dir()
            .map(|d| d.to_path_buf())),
        Some(sub)
    );
}

#[gpui_kit::test]
async fn up_button_navigates_to_parent(cx: &mut TestAppContext) {
    let dir = temp_dir("toolbar_up");
    common::bracket(&dir, "top", 3, 1_000);
    let sub = dir.join("inner");
    std::fs::create_dir_all(&sub).unwrap();
    common::bracket(&sub, "deep", 2, 2_000);
    let (window, bridge) = open_app(cx, &sub);
    assert_eq!(bridge.read_with(cx, |b, _| b.library().items().len()), 2);

    with_window(cx, window, |w, cx| w.click("up", cx));
    let (count, current) = bridge.read_with(cx, |b, _| {
        (
            b.library().items().len(),
            b.session().current_dir().map(|d| d.to_path_buf()),
        )
    });
    assert_eq!(count, 3);
    assert_eq!(current, Some(dir));
}
