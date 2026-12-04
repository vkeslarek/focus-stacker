//! T71: the application view (BROW-01, BROW-02, STK-01).

mod common;

use common::{all_frames_on, group_ids, open_host, settle, temp_dir, thumbs_settled, with_window};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use stacker_core::align::model::Transform;
use stacker_core::image::Size;
use stacker_core::library::{EditOp, ItemId};
use stacker_core::testkit::files;
use stacker_core::testkit::scene::{Scene, render};
use stacker_ui::bridge::CoreBridge;
use stacker_ui::views::app::AppView;
use stacker_ui::views::navigation::open_dir_guarded;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn tiffs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir.join("stacked")) else {
        return Vec::new();
    };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("tif" | "tiff")))
        .collect()
}

fn finished(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) -> bool {
    bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .and_then(|w| w.batch())
            .is_some_and(|b| b.finished())
    })
}

#[gpui_kit::test]
async fn app_opens_start_directory_and_lists_images(cx: &mut TestAppContext) {
    let dir = temp_dir("app_start");
    common::bracket(&dir, "shot", 3, 1_000);
    // The window is built the way `main` builds it: from the start directory.
    let slot: Rc<RefCell<Option<Entity<CoreBridge>>>> = Rc::default();
    let (window, _host_bridge) = {
        let (slot, start) = (slot.clone(), dir.clone());
        open_host(cx, &dir, move |_, cx| {
            let app = AppView::new(&start, cx);
            *slot.borrow_mut() = Some(app.bridge().clone());
            app
        })
    };
    let bridge = slot.borrow().clone().expect("the app built its bridge");
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));

    assert_eq!(
        bridge.read_with(cx, |b, _| b
            .session()
            .current_dir()
            .map(|d| d.to_path_buf())),
        Some(dir)
    );
    with_window(cx, window, |w, _| {
        for (n, name) in ["shot0.png", "shot1.png", "shot2.png"].iter().enumerate() {
            let tile = w.find(("item", n as u32));
            assert_eq!(tile.label(), Some(*name));
            assert!(w.try_find(("thumb", n as u32)).is_some());
        }
        assert!(w.try_find("toolbar").is_some());
    });
}

/// `groups` brackets of four 480 x 320 frames, one library group each, in an
/// `AppView` window, thumbnails ready.
fn batch_app(
    cx: &mut TestAppContext,
    name: &str,
    groups: usize,
) -> (AnyWindowHandle, Entity<CoreBridge>, PathBuf) {
    let dir = temp_dir(name);
    let frame = render(
        &Scene::new(7),
        Size {
            width: 480,
            height: 320,
        },
        &Transform::identity(),
    );
    for g in 0..groups {
        for i in 0..4 {
            let path = dir.join(format!("g{g}_{i}.png"));
            files::write_image(&path, &frame).unwrap();
            files::set_mtime(&path, 1_000 * (g as i64 + 1) + i as i64).unwrap();
        }
    }
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let (window, bridge) = open_host(cx, &dir, AppView::from_bridge);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    for g in 0..groups {
        let items = (0..4).map(|i| ItemId((g * 4 + i) as u32)).collect();
        bridge.update(cx, |b, cx| {
            b.edit(EditOp::CreateGroup { items }, cx).unwrap();
        });
    }
    (window, bridge, dir)
}

/// Selects every group, opens the wizard and starts the batch.
fn start_batch(cx: &mut TestAppContext, window: AnyWindowHandle, bridge: &Entity<CoreBridge>) {
    for id in group_ids(cx, bridge) {
        bridge.update(cx, |b, cx| b.select_group(id, true, cx));
    }
    with_window(cx, window, |w, cx| w.click("focus-stacking", cx));
    cx.run_until_parked();
    all_frames_on(cx, bridge);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    assert!(bridge.read_with(cx, |b, _| b.session().batch_running()));
}

#[gpui_kit::test]
async fn navigating_during_batch_asks_before_cancelling(cx: &mut TestAppContext) {
    let (window, bridge, dir) = batch_app(cx, "app_nav_guard", 6);
    start_batch(cx, window, &bridge);
    let other = dir.join("other");

    // The wizard is modal while the batch runs, so the navigation is asked for
    // the way a shortcut or the folder prompt would: through the guard.
    // "Keep running" leaves the listing and the batch alone.
    with_window(cx, window, |w, cx| {
        open_dir_guarded(bridge.clone(), other.clone(), w, cx)
    });
    cx.run_until_parked();
    with_window(cx, window, |w, _| {
        assert!(w.try_find("ok").is_some(), "the dialog is open");
        assert!(w.find("ok").label().unwrap().contains("Cancel batch"));
        assert!(w.find("cancel").label().unwrap().contains("Keep running"));
    });
    with_window(cx, window, |w, cx| w.click("cancel", cx));
    cx.run_until_parked();
    assert_eq!(
        bridge.read_with(cx, |b, _| b
            .session()
            .current_dir()
            .map(|d| d.to_path_buf())),
        Some(dir.clone())
    );
    assert!(bridge.read_with(cx, |b, _| b.session().batch_running()));
    assert!(!bridge.read_with(cx, |b, _| b.library().items().is_empty()));

    // "Cancel batch" navigates and the batch ends cancelled.
    with_window(cx, window, |w, cx| {
        open_dir_guarded(bridge.clone(), other.clone(), w, cx)
    });
    cx.run_until_parked();
    with_window(cx, window, |w, cx| w.click("ok", cx));
    settle(cx, "navigation", |cx| {
        bridge.read_with(cx, |b, _| {
            b.session().current_dir().map(|d| d.to_path_buf()) == Some(other.clone())
        })
    });
    assert!(!bridge.read_with(cx, |b, _| b.session().batch_running()));
    assert!(bridge.read_with(cx, |b, _| b.session().wizard().is_none()));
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
    let frame = stacker_core::testkit::scene::render(
        &stacker_core::testkit::scene::Scene::new(7),
        stacker_core::image::Size {
            width: 480,
            height: 320,
        },
        &stacker_core::align::model::Transform::identity(),
    );
    for (prefix, base) in [("a", 1_000), ("b", 100_000)] {
        for i in 0..3 {
            let path = dir.join(format!("{prefix}{i}.png"));
            stacker_core::testkit::files::write_image(&path, &frame).unwrap();
            stacker_core::testkit::files::set_mtime(&path, base + i).unwrap();
        }
    }
    let (window, bridge) = open_host(cx, &dir, AppView::from_bridge);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));

    with_window(cx, window, |w, cx| w.click("group-automatically", cx));
    settle(cx, "grouping", |cx| {
        bridge.read_with(cx, |b, _| !b.session().grouping_running())
    });
    let groups = group_ids(cx, &bridge);
    assert_eq!(groups.len(), 2, "two brackets, two groups");

    for g in &groups {
        with_window(cx, window, |w, cx| w.click(("group-select", g.0), cx));
    }
    with_window(cx, window, |w, cx| w.click("focus-stacking", cx));
    cx.run_until_parked();
    all_frames_on(cx, &bridge);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    settle(cx, "batch", |cx| finished(cx, &bridge));
    with_window(cx, window, |w, cx| w.click("wizard-close", cx));
    settle(cx, "dialog closed", |cx| {
        with_window(cx, window, |w, _| w.try_find("wizard-dialog").is_none())
    });

    assert!(bridge.read_with(cx, |b, _| b.session().wizard().is_none()));
    assert_eq!(tiffs(&dir).len(), 2, "one TIFF per group");
}
