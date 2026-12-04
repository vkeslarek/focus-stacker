//! T65: group sections and editing gestures (EDIT-01, STK-01).

mod common;

use common::{group_ids, members, open_host, settle, temp_dir, thumbs_settled, with_window};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Context, Entity, InteractiveElement, IntoElement, Modifiers,
    ParentElement, Render, StatefulInteractiveElement, Styled, TestAppContext, TestSupportExt,
    Window, div,
};
use stacker_core::library::{EditOp, GroupId, ItemId, SelectMode};
use stacker_ui::bridge::CoreBridge;
use stacker_ui::views::browser::BrowserView;
use stacker_ui::views::groups::{GroupSection, SelectionActions};
use std::path::Path;

/// A window around the browser, the selection actions and one section per group.
struct Host {
    bridge: Entity<CoreBridge>,
    browser: Entity<BrowserView>,
}

impl Host {
    fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        Host {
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
            .child(SelectionActions::new(self.bridge.clone()))
            .child(self.browser.clone())
            .children(groups)
    }
}

fn open_app(cx: &mut TestAppContext, dir: &Path) -> (AnyWindowHandle, Entity<CoreBridge>) {
    open_host(cx, dir, Host::new)
}

fn ids(list: &[u32]) -> Vec<ItemId> {
    list.iter().map(|&n| ItemId(n)).collect()
}

/// Four ready items; items 0 and 1 are in one group.
fn app_with_group(
    cx: &mut TestAppContext,
    name: &str,
) -> (AnyWindowHandle, Entity<CoreBridge>, GroupId) {
    let dir = temp_dir(name);
    common::bracket(&dir, "f", 4, 1_000);
    let (window, bridge) = open_app(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    bridge.update(cx, |b, cx| {
        b.edit(
            EditOp::CreateGroup {
                items: ids(&[0, 1]),
            },
            cx,
        )
        .unwrap();
        b.select_item(ItemId(0), SelectMode::Single, cx);
    });
    let group = group_ids(cx, &bridge)[0];
    (window, bridge, group)
}

#[gpui_kit::test]
async fn drag_onto_group_moves_selected_tiles(cx: &mut TestAppContext) {
    let (window, bridge, group) = app_with_group(cx, "groups_drag");
    with_window(cx, window, |w, cx| {
        w.click(("item", 3u32), cx);
        w.click_with_modifiers(("item", 2u32), Modifiers::secondary_key(cx), cx);
    });
    let selected = bridge.read_with(cx, |b, _| b.library().selected_items().to_vec());
    assert_eq!(selected, ids(&[2, 3]));

    with_window(cx, window, |w, cx| {
        w.drag_to(("item", 3u32), ("group", group.0), cx);
    });
    // Capture-time order, not drop order.
    assert_eq!(members(cx, &bridge, group), ids(&[0, 1, 2, 3]));
}

#[gpui_kit::test]
async fn remove_button_ungroups_selection(cx: &mut TestAppContext) {
    let (window, bridge, group) = app_with_group(cx, "groups_remove");
    with_window(cx, window, |w, cx| {
        w.click(("item", 1u32), cx);
        w.click("remove-from-group", cx);
    });
    assert_eq!(members(cx, &bridge, group), ids(&[0]));
    let ungrouped = bridge.read_with(cx, |b, _| b.library().ungrouped());
    assert_eq!(ungrouped, ids(&[1, 2, 3]));
}

#[gpui_kit::test]
async fn new_group_button_creates_group_from_selection(cx: &mut TestAppContext) {
    let (window, bridge, group) = app_with_group(cx, "groups_new");
    with_window(cx, window, |w, cx| {
        w.click(("item", 2u32), cx);
        w.click_with_modifiers(("item", 3u32), Modifiers::secondary_key(cx), cx);
        w.click("new-group-from-selection", cx);
    });
    let all = group_ids(cx, &bridge);
    assert_eq!(all.len(), 2);
    let created = *all.iter().find(|&&g| g != group).unwrap();
    assert_eq!(members(cx, &bridge, created), ids(&[2, 3]));
    assert_eq!(members(cx, &bridge, group), ids(&[0, 1]));
}

#[gpui_kit::test]
async fn delete_group_button_ungroups_members(cx: &mut TestAppContext) {
    let (window, bridge, group) = app_with_group(cx, "groups_delete");
    with_window(cx, window, |w, cx| w.click(("delete-group", group.0), cx));
    assert!(group_ids(cx, &bridge).is_empty());
    let ungrouped = bridge.read_with(cx, |b, _| b.library().ungrouped());
    assert_eq!(ungrouped, ids(&[0, 1, 2, 3]));
}

#[gpui_kit::test]
async fn locked_group_controls_are_disabled(cx: &mut TestAppContext) {
    let (window, bridge, group) = app_with_group(cx, "groups_locked");
    // Item 0 (a member) is selected; item 2 is not in any group.
    with_window(cx, window, |w, _| {
        // An enabled control reports no disabled state.
        assert_ne!(w.find(("delete-group", group.0)).disabled(), Some(true));
        assert_ne!(w.find("remove-from-group").disabled(), Some(true));
    });
    bridge.update(cx, |b, cx| b.lock_groups(&[group], cx));
    with_window(cx, window, |w, cx| {
        assert_eq!(w.find(("delete-group", group.0)).disabled(), Some(true));
        assert_eq!(w.find("remove-from-group").disabled(), Some(true));
        assert_eq!(w.find("new-group-from-selection").disabled(), Some(true));
        // A click on a disabled control changes nothing.
        w.click(("delete-group", group.0), cx);
        w.click("remove-from-group", cx);
    });
    assert_eq!(members(cx, &bridge, group), ids(&[0, 1]));
}
