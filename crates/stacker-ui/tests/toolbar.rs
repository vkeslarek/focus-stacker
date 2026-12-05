//! T56: the toolbar in the browser screen (SCRB-01, SCRB-02, STK-01). Ported
//! from the toolbar view's tests: same names and outcomes, now through
//! `AppShell`.
#![cfg(feature = "fixtures")]

mod widget_support;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{ElementId, TestAppContext};
use stacker_core::api::{GroupButtonView, ItemId};
use widget_support::{
    browser_view, group_ids, group_items, members, open_shell, settle, thumbs_ready, with_window,
};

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
    let dir = widget_support::temp_dir("toolbar_stack");
    widget_support::bracket(&dir, "f", 3, 1_000);
    let (window, shell) = open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));
    group_items(cx, &shell, 0, 1);
    let group = group_ids(&browser_view(cx, &shell))[0];

    with_window(cx, window, |w, cx| {
        assert!(w.try_find("focus-stacking").is_none());
        w.click(checkbox(group.0), cx);
    });
    with_window(cx, window, |w, cx| {
        assert!(w.try_find("focus-stacking").is_some());
        w.click(checkbox(group.0), cx);
    });
    with_window(cx, window, |w, _| {
        assert!(w.try_find("focus-stacking").is_none());
    });
}

#[gpui_kit::test]
async fn regroup_confirmation_dialog_gates_replace(cx: &mut TestAppContext) {
    let dir = widget_support::temp_dir("toolbar_regroup");
    widget_support::bracket(&dir, "a", 3, 1_000);
    let (window, shell) = open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));
    // A manual edit: only item 0 and 1 grouped.
    group_items(cx, &shell, 0, 1);
    let manual = group_ids(&browser_view(cx, &shell))[0];
    let dialog = |part: &'static str| at("confirm-dialog", part);

    // Cancel keeps the groups.
    with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    cx.run_until_parked();
    with_window(cx, window, |w, cx| {
        assert!(w.try_find(dialog("confirm")).is_some(), "dialog is open");
        w.click(dialog("cancel"), cx);
    });
    cx.run_until_parked();
    let view = browser_view(cx, &shell);
    assert_eq!(members(&view, manual), vec![ItemId(0), ItemId(1)]);
    assert!(!grouping_running(&view));
    with_window(cx, window, |w, _| {
        assert!(w.try_find(dialog("confirm")).is_none());
    });

    // Confirm replaces them: the three identical frames form one group.
    with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    cx.run_until_parked();
    with_window(cx, window, |w, cx| w.click(dialog("confirm"), cx));
    settle(cx, "grouping", |cx| {
        !grouping_running(&browser_view(cx, &shell))
    });
    let view = browser_view(cx, &shell);
    let groups = group_ids(&view);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        members(&view, groups[0]),
        vec![ItemId(0), ItemId(1), ItemId(2)]
    );
}

#[gpui_kit::test]
async fn grouping_progress_is_shown(cx: &mut TestAppContext) {
    let dir = widget_support::temp_dir("toolbar_progress");
    widget_support::bracket(&dir, "a", 3, 1_000);
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let (window, shell) = open_shell(cx, &dir);
    // Grouping waits for the thumbnails; the pump task has not run yet, so it
    // is still running while the window handles the next clicks.
    with_window(cx, window, |w, cx| {
        // The new folder shows its loading card, which has no Stop.
        assert!(w.try_find("stop-grouping").is_none());
        w.click("group-automatically", cx);
    });
    assert!(grouping_running(&browser_view(cx, &shell)));
    with_window(cx, window, |w, cx| {
        // The progress card with Stop, and the toolbar button reading the same run.
        assert!(w.try_find("callout").is_some());
        assert!(w.try_find("stop-grouping").is_some());
        assert_eq!(w.find("group-automatically").disabled(), Some(true));
        // Another control still responds.
        w.click(("folder", 0usize), cx);
    });
    assert_eq!(current_dir(&browser_view(cx, &shell)), sub);
}

#[gpui_kit::test]
async fn up_button_navigates_to_parent(cx: &mut TestAppContext) {
    let dir = widget_support::temp_dir("toolbar_up");
    widget_support::bracket(&dir, "top", 3, 1_000);
    let sub = dir.join("inner");
    std::fs::create_dir_all(&sub).unwrap();
    widget_support::bracket(&sub, "deep", 2, 2_000);
    let (window, shell) = open_shell(cx, &sub);
    let count = |cx: &mut TestAppContext| {
        browser_view(cx, &shell)
            .sections
            .iter()
            .map(|s| s.tiles.len())
            .sum::<usize>()
    };
    assert_eq!(count(cx), 2);

    with_window(cx, window, |w, cx| w.click("up", cx));
    assert_eq!(count(cx), 3);
    assert_eq!(current_dir(&browser_view(cx, &shell)), dir);
}
