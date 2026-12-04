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

use gpui_kit::{
    InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    TestSupportExt, Window, div,
};
use stacker_core::library::EditOp;
use stacker_core::wizard::AnalysisState;
use stacker_ui::views::browser::BrowserView;
use stacker_ui::views::groups::{GroupSection, SelectionActions};
use stacker_ui::views::toolbar::Toolbar;

/// The application's views without `AppView`: toolbar, selection actions,
/// browser and the group sections over one bridge.
pub struct Host {
    bridge: Entity<CoreBridge>,
    toolbar: Entity<Toolbar>,
    browser: Entity<BrowserView>,
}

impl Host {
    pub fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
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

/// A temp directory with `groups` brackets of `frames` frames each, opened in
/// a `Host` window, thumbnails ready, and one library group per bracket
/// (created by hand, so the grouping algorithm is not involved).
pub fn host_with_groups(
    cx: &mut TestAppContext,
    name: &str,
    groups: usize,
    frames: usize,
) -> (AnyWindowHandle, Entity<CoreBridge>, PathBuf, Vec<GroupId>) {
    let dir = temp_dir(name);
    for g in 0..groups {
        bracket(&dir, &format!("g{g}_"), frames, 1_000 + 1_000 * g as i64);
    }
    let (window, bridge) = open_host(cx, &dir, Host::new);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    for g in 0..groups {
        let items = (0..frames)
            .map(|i| ItemId((g * frames + i) as u32))
            .collect();
        bridge.update(cx, |b, cx| {
            b.edit(EditOp::CreateGroup { items }, cx).unwrap();
        });
    }
    let ids = group_ids(cx, &bridge);
    (window, bridge, dir, ids)
}

/// Selects `ids`, clicks "Focus stacking" and runs the executor so the dialog
/// is up.
pub fn open_wizard(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    bridge: &Entity<CoreBridge>,
    ids: &[GroupId],
) {
    for &id in ids {
        bridge.update(cx, |b, cx| b.select_group(id, true, cx));
    }
    with_window(cx, window, |w, cx| w.click("focus-stacking", cx));
    cx.run_until_parked();
}

/// Every wizard group's analysis is done.
pub fn analysed(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) -> bool {
    bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .is_some_and(|w| w.groups().iter().all(|g| g.analysis == AnalysisState::Done))
    })
}

/// Switches every frame of every wizard group on, so "Next" does not depend on
/// how the analysis classified the synthetic frames.
pub fn all_frames_on(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) {
    let frames: Vec<_> = bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .map(|w| {
                w.groups()
                    .iter()
                    .flat_map(|g| g.frames.iter().map(move |f| (g.id, f.item)))
                    .collect()
            })
            .unwrap_or_default()
    });
    bridge.update(cx, |b, cx| {
        for (g, item) in frames {
            b.toggle_frame(g, item, true, cx);
        }
    });
}
