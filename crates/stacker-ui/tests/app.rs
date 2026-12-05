//! T71: the application (BROW-01, BROW-02, STK-01). The first two tests run
//! through `AppShell` (T56), and so does the full flow (T63).
#![cfg(feature = "fixtures")]

mod common;
mod widget_support;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use stacker_core::testkit::files;
use std::path::{Path, PathBuf};
use widget_support::{
    all_frames_on, batch_finished, browser_view, group_ids, settle, temp_dir, thumbs_ready,
    with_window, wizard_open, wizard_view,
};

fn tiffs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir.join("stacked")) else {
        return Vec::new();
    };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("tif" | "tiff")))
        .collect()
}

#[gpui_kit::test]
async fn app_opens_start_directory_and_lists_images(cx: &mut TestAppContext) {
    let dir = temp_dir("app_start");
    common::bracket(&dir, "shot", 3, 1_000);
    // The window is built the way `main` builds it: from the start directory.
    let (window, shell) = widget_support::open_shell(cx, &dir);
    widget_support::settle(cx, "thumbnails", |cx| {
        widget_support::thumbs_ready(cx, &shell)
    });

    let view = widget_support::browser_view(cx, &shell);
    let current = view
        .toolbar
        .crumbs
        .iter()
        .find(|c| c.current)
        .map(|c| c.path.clone());
    assert_eq!(current, Some(dir));
    with_window(cx, window, |w, _| {
        for (n, name) in ["shot0.png", "shot1.png", "shot2.png"].iter().enumerate() {
            let tile = w.find(("item", n as u32));
            assert_eq!(tile.label(), Some(*name));
            assert!(
                w.try_find((gpui_kit::ElementId::from(("item", n as u32)), "skeleton"))
                    .is_none()
            );
        }
        assert!(w.try_find("toolbar").is_some());
    });
}

/// `groups` brackets of four 480 x 320 frames, one library group each, in an
/// `AppShell` window, thumbnails ready.
fn batch_shell(
    cx: &mut TestAppContext,
    name: &str,
    groups: u32,
) -> (AnyWindowHandle, Entity<stacker_ui::app::AppShell>, PathBuf) {
    let dir = temp_dir(name);
    for g in 0..groups {
        for i in 0..4 {
            let path = dir.join(format!("g{g}_{i}.png"));
            files::write_scene(&path, 7, 480, 320).unwrap();
            files::set_mtime(&path, 1_000 * (i64::from(g) + 1) + i).unwrap();
        }
    }
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let (window, shell) = widget_support::open_shell(cx, &dir);
    widget_support::settle(cx, "thumbnails", |cx| {
        widget_support::thumbs_ready(cx, &shell)
    });
    for g in 0..groups {
        widget_support::group_items(cx, &shell, g * 4, g * 4 + 3);
    }
    (window, shell, dir)
}

/// Checks every group, opens the wizard and starts the batch.
fn start_batch_shell(cx: &mut TestAppContext, shell: &Entity<stacker_ui::app::AppShell>) {
    use stacker_core::api::Command;
    for group in widget_support::group_ids(&widget_support::browser_view(cx, shell)) {
        widget_support::command(
            cx,
            shell,
            Command::SetGroupChecked {
                group,
                checked: true,
            },
        )
        .unwrap();
    }
    for c in [Command::OpenWizard, Command::Next, Command::StartStacking] {
        widget_support::command(cx, shell, c).unwrap();
    }
}

fn batch_running(cx: &mut TestAppContext, shell: &Entity<stacker_ui::app::AppShell>) -> bool {
    let handle = shell.read_with(cx, |s, _| s.handle().clone());
    handle.update(cx, |h, _| {
        h.wizard().is_some_and(|w| {
            matches!(
                &w.body,
                stacker_core::api::WizardBody::Processing(p) if p.heading.starts_with("Stacking")
            )
        })
    })
}

fn current_dir(cx: &mut TestAppContext, shell: &Entity<stacker_ui::app::AppShell>) -> PathBuf {
    widget_support::browser_view(cx, shell)
        .toolbar
        .crumbs
        .iter()
        .find(|c| c.current)
        .map(|c| c.path.clone())
        .expect("a current crumb")
}

#[gpui_kit::test]
async fn navigating_during_batch_asks_before_cancelling(cx: &mut TestAppContext) {
    use stacker_core::api::Command;
    let (window, shell, dir) = batch_shell(cx, "app_nav_guard", 6);
    start_batch_shell(cx, &shell);
    assert!(batch_running(cx, &shell));
    let other = dir.join("other");
    let dialog = |part: &'static str| (gpui_kit::ElementId::from("confirm-dialog"), part);

    // Leaving the folder is asked for the way a shortcut or the folder prompt
    // would: through the command. "Keep stacking" leaves the listing and the
    // batch alone.
    assert!(matches!(
        widget_support::command(cx, &shell, Command::OpenFolder(other.clone())),
        Ok(stacker_core::api::Outcome::NeedsConfirmation(_))
    ));
    cx.run_until_parked();
    with_window(cx, window, |w, _| {
        assert!(
            w.try_find(dialog("confirm")).is_some(),
            "the dialog is open"
        );
        assert!(
            w.find(dialog("confirm"))
                .label()
                .unwrap()
                .contains("Cancel batch")
        );
        assert!(
            w.find(dialog("cancel"))
                .label()
                .unwrap()
                .contains("Keep stacking")
        );
    });
    with_window(cx, window, |w, cx| w.click(dialog("cancel"), cx));
    cx.run_until_parked();
    assert_eq!(current_dir(cx, &shell), dir);
    assert!(batch_running(cx, &shell));
    assert!(
        !widget_support::browser_view(cx, &shell)
            .sections
            .iter()
            .all(|s| s.tiles.is_empty())
    );

    // "Cancel batch and leave" navigates and the batch ends cancelled.
    assert!(matches!(
        widget_support::command(cx, &shell, Command::OpenFolder(other.clone())),
        Ok(stacker_core::api::Outcome::NeedsConfirmation(_))
    ));
    cx.run_until_parked();
    with_window(cx, window, |w, cx| w.click(dialog("confirm"), cx));
    widget_support::settle(cx, "navigation", |cx| current_dir(cx, &shell) == other);
    assert!(!batch_running(cx, &shell));
    let handle = shell.read_with(cx, |s, _| s.handle().clone());
    assert!(handle.update(cx, |h, _| h.wizard().is_none()));
    // The worker stops after the current frame operation: wait for it, then
    // the batch has not stacked every group.
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert!(
        tiffs(&dir).len() < 6,
        "the batch was cancelled: {} of 6 groups were stacked",
        tiffs(&dir).len()
    );
}

#[gpui_kit::test]
async fn full_flow_from_folder_to_tiffs(cx: &mut TestAppContext) {
    let dir = temp_dir("app_full_flow");
    // Two brackets far apart in time: two groups.
    // Frames large enough for the outlier metrics (they compare planes reduced
    // to 1/8), so processing does not leave them out as unmeasurable.
    for (prefix, base) in [("a", 1_000), ("b", 100_000)] {
        for i in 0..3 {
            let path = dir.join(format!("{prefix}{i}.png"));
            files::write_scene(&path, 7, 480, 320).unwrap();
            files::set_mtime(&path, base + i).unwrap();
        }
    }
    let (window, shell) = widget_support::open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));

    with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    settle(cx, "grouping", |cx| {
        !matches!(
            browser_view(cx, &shell).toolbar.group_button,
            stacker_core::api::GroupButtonView::Running { .. }
        )
    });
    let groups = group_ids(&browser_view(cx, &shell));
    assert_eq!(groups.len(), 2, "two brackets, two groups");

    for g in &groups {
        with_window(cx, window, |w, cx| {
            w.click(
                widget_support::at(widget_support::at(("group", g.0), "header"), "checkbox"),
                cx,
            );
        });
    }
    with_window(cx, window, |w, cx| w.click("focus-stacking", cx));
    cx.run_until_parked();
    all_frames_on(cx, &shell);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    settle(cx, "batch", |cx| batch_finished(cx, &shell));
    with_window(cx, window, |w, cx| w.click("wizard-close", cx));
    settle(cx, "dialog closed", |cx| !wizard_open(cx, window));

    assert!(wizard_view(cx, &shell).is_none());
    assert_eq!(tiffs(&dir).len(), 2, "one TIFF per group");
}
