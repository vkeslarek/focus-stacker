//! Shared helpers of the UI tests: temp directories of small synthetic images
//! and a headless window around a view.
#![allow(dead_code)]

use stacker_core::align::model::Transform;
use stacker_core::image::{Rgb16, Size};
use stacker_core::testkit::files;
use stacker_core::testkit::scene::{Scene, render};
use std::path::{Path, PathBuf};

/// An empty directory under `CARGO_TARGET_TMPDIR` (on disk, not in `/tmp`).
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn scene_frame(seed: u64) -> Rgb16 {
    render(
        &Scene::new(seed),
        Size {
            width: 96,
            height: 64,
        },
        &Transform::identity(),
    )
}

/// `n` identical frames one second apart (they form one group when grouped).
pub fn bracket(dir: &Path, prefix: &str, n: usize, base_time: i64) -> Vec<PathBuf> {
    (0..n)
        .map(|i| {
            let path = dir.join(format!("{prefix}{i}.png"));
            files::write_image(&path, &scene_frame(7)).unwrap();
            files::set_mtime(&path, base_time + i as i64).unwrap();
            path
        })
        .collect()
}

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Context, Entity, Point, Render, TestAppContext,
    WindowBounds, WindowOptions, px, size,
};
use stacker_core::library::{GroupId, ItemId, ItemState};
use stacker_ui::bridge::CoreBridge;

/// Opens a host view over a fresh `CoreBridge` that has opened `dir`, in a
/// headless 1024 x 700 window.
pub fn open_host<V: Render + 'static>(
    cx: &mut TestAppContext,
    dir: &Path,
    build: impl FnOnce(Entity<CoreBridge>, &mut Context<V>) -> V,
) -> (AnyWindowHandle, Entity<CoreBridge>) {
    cx.update(gpui_kit::init);
    // Worker threads are real; the test scheduler must wait for them.
    cx.executor().allow_parking();
    let bridge = cx.new(CoreBridge::new);
    bridge.update(cx, |b, cx| {
        b.open_dir(dir, cx);
    });
    let host = bridge.clone();
    let (window, _view) = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1024.), px(700.)),
            })),
            ..stacker_ui::window_options()
        };
        gpui_kit::open_window(options, cx, move |_, cx| cx.new(|cx| build(host, cx)))
            .expect("open headless window")
    });
    (window, bridge)
}

/// Runs `f` on the window after a fresh frame.
pub fn with_window<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App) -> R,
) -> R {
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        f(w, cx)
    })
    .unwrap()
}

/// Pumps the executor (and so the bridge) until `done` holds; fails after 60 s.
pub fn settle(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    let start = std::time::Instant::now();
    cx.run_until_parked();
    while !done(cx) {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(60),
            "timeout: {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.run_until_parked();
    }
}

/// Every item has left the pending state.
pub fn thumbs_settled(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) -> bool {
    bridge.read_with(cx, |b, _| {
        b.library()
            .items()
            .iter()
            .all(|i| !matches!(i.state, ItemState::Pending))
    })
}

pub fn group_ids(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) -> Vec<GroupId> {
    bridge.read_with(cx, |b, _| {
        b.library().groups().iter().map(|g| g.id).collect()
    })
}

pub fn members(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>, g: GroupId) -> Vec<ItemId> {
    bridge.read_with(cx, |b, _| {
        b.library()
            .group(g)
            .map(|g| g.members.clone())
            .unwrap_or_default()
    })
}
