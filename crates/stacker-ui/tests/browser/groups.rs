//! T56: group sections and editing gestures (EDIT-01, STK-01, SCRB-02,
//! SCRB-03). Ported from the group view's tests: same names and outcomes, now
//! through `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, TestAppContext};
use stacker_core::api::{Command, GroupId, ItemId, SelectMode};
use stacker_core::testkit::files::TestFiles;
use stacker_ui::application::ApplicationShell;
use stacker_ui_fixtures::{ShellHarness, SyntheticFolder, TemporaryFolder};

/// Shells with groups to edit.
struct GroupedShell;

impl GroupedShell {
    /// The item ids with the numbers in `list`.
    fn item_ids(list: &[u32]) -> Vec<ItemId> {
        list.iter().map(|&number| ItemId(number)).collect()
    }

    /// Four ready items; items 0 and 1 are in one group, item 0 is selected.
    fn with_one_group(
        cx: &mut TestAppContext,
        name: &str,
    ) -> (AnyWindowHandle, Entity<ApplicationShell>, GroupId) {
        let folder = TemporaryFolder::create(name);
        SyntheticFolder::write_bracket(&folder, "f", 4, 1_000);
        let (window, shell) = ShellHarness::open(cx, &folder);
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

    /// A group of four 480 x 320 frames, item 0 selected, whose batch runs while
    /// the wizard is minimized: the group is locked. Another folder to leave for.
    fn locked(
        cx: &mut TestAppContext,
        name: &str,
    ) -> (AnyWindowHandle, Entity<ApplicationShell>, GroupId) {
        let folder = TemporaryFolder::create(name);
        for group in 0..6u32 {
            for frame in 0..4u32 {
                let path = folder.join(format!("g{group}_{frame}.png"));
                TestFiles::write_scene(&path, 7, 480, 320).unwrap();
                TestFiles::set_modified_time(
                    &path,
                    1_000 * (i64::from(group) + 1) + i64::from(frame),
                )
                .unwrap();
            }
        }
        let (window, shell) = ShellHarness::open(cx, &folder);
        ShellHarness::settle(cx, "thumbnails", |cx| {
            ShellHarness::thumbnails_ready(cx, &shell)
        });
        for group in 0..6u32 {
            ShellHarness::group_items(cx, &shell, group * 4, group * 4 + 3);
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
        for checked_group in ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell)) {
            ShellHarness::command(
                cx,
                &shell,
                Command::SetGroupChecked {
                    group: checked_group,
                    checked: true,
                },
            )
            .unwrap();
        }
        for command in [Command::OpenWizard, Command::Next, Command::StartStacking] {
            ShellHarness::command(cx, &shell, command).unwrap();
        }
        ShellHarness::command(cx, &shell, Command::MinimizeWizard).unwrap();
        (window, shell, group)
    }
}

/// Dragging a selected tile onto a group moves every selected tile into it.
#[gpui_kit::test]
async fn drag_onto_group_moves_selected_tiles(cx: &mut TestAppContext) {
    let (window, shell, group) = GroupedShell::with_one_group(cx, "groups_drag");
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(("item", 3u32), cx);
        window.click_with_modifiers(("item", 2u32), Modifiers::secondary_key(cx), cx);
    });
    let selected: Vec<_> = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|section| {
            section
                .tiles
                .iter()
                .filter(|tile| tile.selected)
                .map(|tile| tile.item)
        })
        .collect();
    assert_eq!(selected, GroupedShell::item_ids(&[2, 3]));

    ShellHarness::with_window(cx, window, |window, cx| {
        window.drag_to(("item", 3u32), ("group", group.0), cx);
    });
    // Capture-time order, not drop order.
    assert_eq!(
        ShellHarness::members(&ShellHarness::browser_view(cx, &shell), group),
        GroupedShell::item_ids(&[0, 1, 2, 3])
    );
}

/// The remove button takes the selected tile out of its group.
#[gpui_kit::test]
async fn remove_button_ungroups_selection(cx: &mut TestAppContext) {
    let (window, shell, group) = GroupedShell::with_one_group(cx, "groups_remove");
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(("item", 1u32), cx);
        window.click("remove-from-group", cx);
    });
    let view = ShellHarness::browser_view(cx, &shell);
    assert_eq!(
        ShellHarness::members(&view, group),
        GroupedShell::item_ids(&[0])
    );
    assert_eq!(
        ShellHarness::ungrouped(&view),
        GroupedShell::item_ids(&[1, 2, 3])
    );
}

/// The new-group button makes a group of the selected tiles.
#[gpui_kit::test]
async fn new_group_button_creates_group_from_selection(cx: &mut TestAppContext) {
    let (window, shell, group) = GroupedShell::with_one_group(cx, "groups_new");
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(("item", 2u32), cx);
        window.click_with_modifiers(("item", 3u32), Modifiers::secondary_key(cx), cx);
        window.click("new-group-from-selection", cx);
    });
    let view = ShellHarness::browser_view(cx, &shell);
    let all = ShellHarness::group_ids(&view);
    assert_eq!(all.len(), 2);
    let created = *all.iter().find(|&&candidate| candidate != group).unwrap();
    assert_eq!(
        ShellHarness::members(&view, created),
        GroupedShell::item_ids(&[2, 3])
    );
    assert_eq!(
        ShellHarness::members(&view, group),
        GroupedShell::item_ids(&[0, 1])
    );
}

/// The delete button of a group frees its members.
#[gpui_kit::test]
async fn delete_group_button_ungroups_members(cx: &mut TestAppContext) {
    let (window, shell, group) = GroupedShell::with_one_group(cx, "groups_delete");
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(("delete-group", group.0), cx)
    });
    let view = ShellHarness::browser_view(cx, &shell);
    assert!(ShellHarness::group_ids(&view).is_empty());
    assert_eq!(
        ShellHarness::ungrouped(&view),
        GroupedShell::item_ids(&[0, 1, 2, 3])
    );
}

/// While its batch runs, the controls of a group are disabled and a click on them changes nothing.
#[gpui_kit::test]
async fn locked_group_controls_are_disabled(cx: &mut TestAppContext) {
    // An unlocked group's controls report no disabled state.
    let (window, _shell, group) = GroupedShell::with_one_group(cx, "groups_unlocked");
    ShellHarness::with_window(cx, window, |window, _| {
        assert_ne!(
            window.find(("delete-group", group.0)).disabled(),
            Some(true)
        );
        assert_ne!(window.find("remove-from-group").disabled(), Some(true));
    });

    // Item 0 (a member) is selected; its group is in the running batch.
    let (window, shell, group) = GroupedShell::locked(cx, "groups_locked");
    ShellHarness::with_window(cx, window, |window, cx| {
        assert_eq!(
            window.find(("delete-group", group.0)).disabled(),
            Some(true)
        );
        assert_eq!(window.find("remove-from-group").disabled(), Some(true));
        assert_eq!(
            window.find("new-group-from-selection").disabled(),
            Some(true)
        );
        // The minimized batch shows its strip.
        assert!(window.try_find("batch-bar").is_some());
        // A click on a disabled control changes nothing.
        window.click(("delete-group", group.0), cx);
        window.click("remove-from-group", cx);
    });
    assert_eq!(
        ShellHarness::members(&ShellHarness::browser_view(cx, &shell), group),
        GroupedShell::item_ids(&[0, 1, 2, 3])
    );
    ShellHarness::command(cx, &shell, Command::CancelBatch).unwrap();
}
