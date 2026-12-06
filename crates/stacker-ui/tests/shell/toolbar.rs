//! T56: the toolbar in the browser screen (SCRB-01, SCRB-02, STK-01). Ported
//! from the toolbar view's tests: same names and outcomes, now through
//! `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext};
use stacker_core::api::{GroupButtonView, ItemId};
use stacker_ui_fixtures::{ProbeWindow, ShellHarness, SyntheticFolder, TemporaryFolder};

/// Element ids and view-data of the toolbar tests.
struct ToolbarProbe;

impl ToolbarProbe {
    /// The checkbox in the header of group `group`.
    fn checkbox(group: u32) -> ElementId {
        ProbeWindow::at_element(
            ProbeWindow::at_element(("group", group), "header"),
            "checkbox",
        )
    }

    /// Whether the group button of `view` shows grouping in progress.
    fn grouping_running(view: &stacker_core::api::BrowserView) -> bool {
        matches!(view.toolbar.group_button, GroupButtonView::Running { .. })
    }
}

/// The Focus stacking button appears when a group is checked and goes when none is.
#[gpui_kit::test]
async fn focus_stacking_button_follows_group_selection(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("toolbar_stack");
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::group_items(cx, &shell, 0, 1);
    let group = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];

    ShellHarness::with_window(cx, window, |window, cx| {
        assert!(window.try_find("focus-stacking").is_none());
        window.click(ToolbarProbe::checkbox(group.0), cx);
    });
    ShellHarness::with_window(cx, window, |window, cx| {
        assert!(window.try_find("focus-stacking").is_some());
        window.click(ToolbarProbe::checkbox(group.0), cx);
    });
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("focus-stacking").is_none());
    });
}

/// Regrouping over manual groups asks first and replaces them only after the confirmation.
#[gpui_kit::test]
async fn toolbar_regroup_confirm_gates_replace(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("toolbar_regroup");
    SyntheticFolder::write_bracket(&folder, "a", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    // A manual edit: only item 0 and 1 grouped.
    ShellHarness::group_items(cx, &shell, 0, 1);
    let manual = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];
    let dialog = |part: &'static str| ProbeWindow::at_element("confirm-dialog", part);

    // Cancel keeps the groups.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("group-automatically", cx)
    });
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, cx| {
        assert!(
            window.try_find(dialog("confirm")).is_some(),
            "dialog is open"
        );
        window.click(dialog("cancel"), cx);
    });
    cx.run_until_parked();
    let view = ShellHarness::browser_view(cx, &shell);
    assert_eq!(
        ShellHarness::members(&view, manual),
        vec![ItemId(0), ItemId(1)]
    );
    assert!(!ToolbarProbe::grouping_running(&view));
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find(dialog("confirm")).is_none());
    });

    // Confirm replaces them: the three identical frames form one group.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("group-automatically", cx)
    });
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, cx| window.click(dialog("confirm"), cx));
    ShellHarness::settle(cx, "grouping", |cx| {
        !ToolbarProbe::grouping_running(&ShellHarness::browser_view(cx, &shell))
    });
    let view = ShellHarness::browser_view(cx, &shell);
    let groups = ShellHarness::group_ids(&view);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        ShellHarness::members(&view, groups[0]),
        vec![ItemId(0), ItemId(1), ItemId(2)]
    );
}

/// The group button shows grouping progress while the grouping runs.
#[gpui_kit::test]
async fn grouping_progress_is_shown(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("toolbar_progress");
    SyntheticFolder::write_bracket(&folder, "a", 3, 1_000);
    let subfolder = folder.join("sub");
    std::fs::create_dir_all(&subfolder).unwrap();
    let (window, shell) = ShellHarness::open(cx, &folder);
    // Grouping waits for the thumbnails; the pump task has not run yet, so it
    // is still running while the window handles the next clicks.
    ShellHarness::with_window(cx, window, |window, cx| {
        // The new folder shows its loading card, which has no Stop.
        assert!(window.try_find("stop-grouping").is_none());
        window.click("group-automatically", cx);
    });
    assert!(ToolbarProbe::grouping_running(&ShellHarness::browser_view(
        cx, &shell
    )));
    ShellHarness::with_window(cx, window, |window, cx| {
        // The progress card with Stop, and the toolbar button reading the same run.
        assert!(window.try_find("callout").is_some());
        assert!(window.try_find("stop-grouping").is_some());
        assert_eq!(window.find("group-automatically").disabled(), Some(true));
        // Another control still responds.
        window.click(("folder", 0usize), cx);
    });
    assert_eq!(
        ShellHarness::current_folder(&ShellHarness::browser_view(cx, &shell)),
        subfolder
    );
}

/// The up button opens the parent of the current folder.
#[gpui_kit::test]
async fn up_button_navigates_to_parent(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("toolbar_up");
    SyntheticFolder::write_bracket(&folder, "top", 3, 1_000);
    let subfolder = folder.join("inner");
    std::fs::create_dir_all(&subfolder).unwrap();
    SyntheticFolder::write_bracket(&subfolder, "deep", 2, 2_000);
    let (window, shell) = ShellHarness::open(cx, &subfolder);
    let count = |cx: &mut TestAppContext| {
        ShellHarness::browser_view(cx, &shell)
            .sections
            .iter()
            .map(|section| section.tiles.len())
            .sum::<usize>()
    };
    assert_eq!(count(cx), 2);

    ShellHarness::with_window(cx, window, |window, cx| window.click("up", cx));
    assert_eq!(count(cx), 3);
    assert_eq!(
        ShellHarness::current_folder(&ShellHarness::browser_view(cx, &shell)),
        folder
    );
}
