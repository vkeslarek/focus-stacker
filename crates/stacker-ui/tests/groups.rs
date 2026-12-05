//! T56: group sections and editing gestures (EDIT-01, STK-01, SCRB-02,
//! SCRB-03). Ported from the group view's tests: same names and outcomes, now
//! through `AppShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext};
use stacker_core::api::{Command, GroupId, ItemId, SelectMode};
use stacker_core::testkit::files;
use stacker_ui::app::AppShell;
use stacker_ui_fixtures::{ShellHarness, SyntheticFolder, TemporaryFolder};

fn ids(list: &[u32]) -> Vec<ItemId> {
    list.iter().map(|&n| ItemId(n)).collect()
}

/// Four ready items; items 0 and 1 are in one group, item 0 is selected.
fn app_with_group(
    cx: &mut TestAppContext,
    name: &str,
) -> (AnyWindowHandle, Entity<AppShell>, GroupId) {
    let dir = TemporaryFolder::create(name);
    SyntheticFolder::write_bracket(&dir, "f", 4, 1_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::group_items(cx, &shell, 0, 1);
    ShellHarness::command(
        cx,
        &shell,
        Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Single,
        },
    )
    .unwrap();
    let group = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];
    (window, shell, group)
}

#[gpui_kit::test]
async fn drag_onto_group_moves_selected_tiles(cx: &mut TestAppContext) {
    let (window, shell, group) = app_with_group(cx, "groups_drag");
    ShellHarness::with_window(cx, window, |w, cx| {
        w.click(("item", 3u32), cx);
        w.click_with_modifiers(("item", 2u32), Modifiers::secondary_key(cx), cx);
    });
    let selected: Vec<_> = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|s| s.tiles.iter().filter(|t| t.selected).map(|t| t.item))
        .collect();
    assert_eq!(selected, ids(&[2, 3]));

    ShellHarness::with_window(cx, window, |w, cx| {
        w.drag_to(("item", 3u32), ("group", group.0), cx);
    });
    // Capture-time order, not drop order.
    assert_eq!(
        ShellHarness::members(&ShellHarness::browser_view(cx, &shell), group),
        ids(&[0, 1, 2, 3])
    );
}

#[gpui_kit::test]
async fn remove_button_ungroups_selection(cx: &mut TestAppContext) {
    let (window, shell, group) = app_with_group(cx, "groups_remove");
    ShellHarness::with_window(cx, window, |w, cx| {
        w.click(("item", 1u32), cx);
        w.click("remove-from-group", cx);
    });
    let view = ShellHarness::browser_view(cx, &shell);
    assert_eq!(ShellHarness::members(&view, group), ids(&[0]));
    assert_eq!(ShellHarness::ungrouped(&view), ids(&[1, 2, 3]));
}

#[gpui_kit::test]
async fn new_group_button_creates_group_from_selection(cx: &mut TestAppContext) {
    let (window, shell, group) = app_with_group(cx, "groups_new");
    ShellHarness::with_window(cx, window, |w, cx| {
        w.click(("item", 2u32), cx);
        w.click_with_modifiers(("item", 3u32), Modifiers::secondary_key(cx), cx);
        w.click("new-group-from-selection", cx);
    });
    let view = ShellHarness::browser_view(cx, &shell);
    let all = ShellHarness::group_ids(&view);
    assert_eq!(all.len(), 2);
    let created = *all.iter().find(|&&g| g != group).unwrap();
    assert_eq!(ShellHarness::members(&view, created), ids(&[2, 3]));
    assert_eq!(ShellHarness::members(&view, group), ids(&[0, 1]));
}

#[gpui_kit::test]
async fn delete_group_button_ungroups_members(cx: &mut TestAppContext) {
    let (window, shell, group) = app_with_group(cx, "groups_delete");
    ShellHarness::with_window(cx, window, |w, cx| w.click(("delete-group", group.0), cx));
    let view = ShellHarness::browser_view(cx, &shell);
    assert!(ShellHarness::group_ids(&view).is_empty());
    assert_eq!(ShellHarness::ungrouped(&view), ids(&[0, 1, 2, 3]));
}

/// A group of four 480 x 320 frames, item 0 selected, whose batch runs while
/// the wizard is minimized: the group is locked. Another folder to leave for.
fn locked_app(cx: &mut TestAppContext, name: &str) -> (AnyWindowHandle, Entity<AppShell>, GroupId) {
    let dir = TemporaryFolder::create(name);
    for g in 0..6u32 {
        for i in 0..4u32 {
            let path = dir.join(format!("g{g}_{i}.png"));
            files::write_scene(&path, 7, 480, 320).unwrap();
            files::set_mtime(&path, 1_000 * (i64::from(g) + 1) + i64::from(i)).unwrap();
        }
    }
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    for g in 0..6u32 {
        ShellHarness::group_items(cx, &shell, g * 4, g * 4 + 3);
    }
    ShellHarness::command(
        cx,
        &shell,
        Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Single,
        },
    )
    .unwrap();
    let group = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];
    for g in ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell)) {
        ShellHarness::command(
            cx,
            &shell,
            Command::SetGroupChecked {
                group: g,
                checked: true,
            },
        )
        .unwrap();
    }
    for c in [Command::OpenWizard, Command::Next, Command::StartStacking] {
        ShellHarness::command(cx, &shell, c).unwrap();
    }
    ShellHarness::command(cx, &shell, Command::MinimizeWizard).unwrap();
    (window, shell, group)
}

#[gpui_kit::test]
async fn locked_group_controls_are_disabled(cx: &mut TestAppContext) {
    // An unlocked group's controls report no disabled state.
    let (window, _shell, group) = app_with_group(cx, "groups_unlocked");
    ShellHarness::with_window(cx, window, |w, _| {
        assert_ne!(w.find(("delete-group", group.0)).disabled(), Some(true));
        assert_ne!(w.find("remove-from-group").disabled(), Some(true));
    });

    // Item 0 (a member) is selected; its group is in the running batch.
    let (window, shell, group) = locked_app(cx, "groups_locked");
    ShellHarness::with_window(cx, window, |w, cx| {
        assert_eq!(w.find(("delete-group", group.0)).disabled(), Some(true));
        assert_eq!(w.find("remove-from-group").disabled(), Some(true));
        assert_eq!(w.find("new-group-from-selection").disabled(), Some(true));
        // The minimized batch shows its strip.
        assert!(w.try_find("batch-bar").is_some());
        // A click on a disabled control changes nothing.
        w.click(("delete-group", group.0), cx);
        w.click("remove-from-group", cx);
    });
    assert_eq!(
        ShellHarness::members(&ShellHarness::browser_view(cx, &shell), group),
        ids(&[0, 1, 2, 3])
    );
    ShellHarness::command(cx, &shell, Command::CancelBatch).unwrap();
}
