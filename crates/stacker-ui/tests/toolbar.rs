//! T56: the toolbar in the browser screen (SCRB-01, SCRB-02, STK-01). Ported
//! from the toolbar view's tests: same names and outcomes, now through
//! `AppShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext};
use stacker_core::api::{GroupButtonView, ItemId};
use stacker_ui_fixtures::{ShellHarness, SyntheticFolder, TemporaryFolder};

fn at(root: impl Into<ElementId>, name: &'static str) -> ElementId {
    (root.into(), name).into()
}

fn checkbox(group: u32) -> ElementId {
    at(at(("group", group), "header"), "checkbox")
}

fn current_dir(view: &stacker_core::api::BrowserView) -> std::path::PathBuf {
    view.toolbar
        .crumbs
        .iter()
        .find(|c| c.current)
        .map(|c| c.path.clone())
        .expect("a current crumb")
}

fn grouping_running(view: &stacker_core::api::BrowserView) -> bool {
    matches!(view.toolbar.group_button, GroupButtonView::Running { .. })
}

#[gpui_kit::test]
async fn focus_stacking_button_follows_group_selection(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("toolbar_stack");
    SyntheticFolder::write_bracket(&dir, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::group_items(cx, &shell, 0, 1);
    let group = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];

    ShellHarness::with_window(cx, window, |w, cx| {
        assert!(w.try_find("focus-stacking").is_none());
        w.click(checkbox(group.0), cx);
    });
    ShellHarness::with_window(cx, window, |w, cx| {
        assert!(w.try_find("focus-stacking").is_some());
        w.click(checkbox(group.0), cx);
    });
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("focus-stacking").is_none());
    });
}

#[gpui_kit::test]
async fn toolbar_regroup_confirm_gates_replace(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("toolbar_regroup");
    SyntheticFolder::write_bracket(&dir, "a", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    // A manual edit: only item 0 and 1 grouped.
    ShellHarness::group_items(cx, &shell, 0, 1);
    let manual = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell))[0];
    let dialog = |part: &'static str| at("confirm-dialog", part);

    // Cancel keeps the groups.
    ShellHarness::with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |w, cx| {
        assert!(w.try_find(dialog("confirm")).is_some(), "dialog is open");
        w.click(dialog("cancel"), cx);
    });
    cx.run_until_parked();
    let view = ShellHarness::browser_view(cx, &shell);
    assert_eq!(
        ShellHarness::members(&view, manual),
        vec![ItemId(0), ItemId(1)]
    );
    assert!(!grouping_running(&view));
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find(dialog("confirm")).is_none());
    });

    // Confirm replaces them: the three identical frames form one group.
    ShellHarness::with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |w, cx| w.click(dialog("confirm"), cx));
    ShellHarness::settle(cx, "grouping", |cx| {
        !grouping_running(&ShellHarness::browser_view(cx, &shell))
    });
    let view = ShellHarness::browser_view(cx, &shell);
    let groups = ShellHarness::group_ids(&view);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        ShellHarness::members(&view, groups[0]),
        vec![ItemId(0), ItemId(1), ItemId(2)]
    );
}

#[gpui_kit::test]
async fn grouping_progress_is_shown(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("toolbar_progress");
    SyntheticFolder::write_bracket(&dir, "a", 3, 1_000);
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let (window, shell) = ShellHarness::open(cx, &dir);
    // Grouping waits for the thumbnails; the pump task has not run yet, so it
    // is still running while the window handles the next clicks.
    ShellHarness::with_window(cx, window, |w, cx| {
        // The new folder shows its loading card, which has no Stop.
        assert!(w.try_find("stop-grouping").is_none());
        w.click("group-automatically", cx);
    });
    assert!(grouping_running(&ShellHarness::browser_view(cx, &shell)));
    ShellHarness::with_window(cx, window, |w, cx| {
        // The progress card with Stop, and the toolbar button reading the same run.
        assert!(w.try_find("callout").is_some());
        assert!(w.try_find("stop-grouping").is_some());
        assert_eq!(w.find("group-automatically").disabled(), Some(true));
        // Another control still responds.
        w.click(("folder", 0usize), cx);
    });
    assert_eq!(current_dir(&ShellHarness::browser_view(cx, &shell)), sub);
}

#[gpui_kit::test]
async fn up_button_navigates_to_parent(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("toolbar_up");
    SyntheticFolder::write_bracket(&dir, "top", 3, 1_000);
    let sub = dir.join("inner");
    std::fs::create_dir_all(&sub).unwrap();
    SyntheticFolder::write_bracket(&sub, "deep", 2, 2_000);
    let (window, shell) = ShellHarness::open(cx, &sub);
    let count = |cx: &mut TestAppContext| {
        ShellHarness::browser_view(cx, &shell)
            .sections
            .iter()
            .map(|s| s.tiles.len())
            .sum::<usize>()
    };
    assert_eq!(count(cx), 2);

    ShellHarness::with_window(cx, window, |w, cx| w.click("up", cx));
    assert_eq!(count(cx), 3);
    assert_eq!(current_dir(&ShellHarness::browser_view(cx, &shell)), dir);
}
