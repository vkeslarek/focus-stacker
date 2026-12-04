//! T64: the browser view (BROW-01, BROW-02, BROW-03).

mod common;

use common::{open_host, settle, temp_dir, thumbs_settled, with_window};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, TestAppContext, TestSupportExt, Window, div,
};
use stacker_core::library::{ItemId, ItemState};
use stacker_core::testkit::files;
use stacker_ui::bridge::CoreBridge;
use stacker_ui::views::browser::BrowserView;
use std::path::Path;

/// A window around the browser view alone.
struct Host {
    browser: Entity<BrowserView>,
}

impl Host {
    fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        Host {
            browser: cx.new(|cx| BrowserView::new(bridge, cx)),
        }
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("host")
            .test_support()
            .size_full()
            .child(self.browser.clone())
    }
}

fn open_app(cx: &mut TestAppContext, dir: &Path) -> (AnyWindowHandle, Entity<CoreBridge>) {
    open_host(cx, dir, Host::new)
}

#[gpui_kit::test]
async fn browser_tile_shows_thumbnail_and_file_name(cx: &mut TestAppContext) {
    let dir = temp_dir("browser_tiles");
    common::bracket(&dir, "shot", 3, 1_000);
    let (window, bridge) = open_app(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));

    let names: Vec<String> = bridge.read_with(cx, |b, _| {
        b.library()
            .items()
            .iter()
            .map(|i| i.file_name.clone())
            .collect()
    });
    assert_eq!(names, ["shot0.png", "shot1.png", "shot2.png"]);
    with_window(cx, window, |w, _| {
        for (n, name) in names.iter().enumerate() {
            let tile = w.find(("item", n as u32));
            assert_eq!(tile.label(), Some(name.as_str()));
            assert!(w.try_find(("thumb", n as u32)).is_some(), "image of {name}");
            assert!(w.try_find(("placeholder", n as u32)).is_none());
        }
    });
}

#[gpui_kit::test]
async fn pending_tiles_show_placeholder_and_window_handles_clicks(cx: &mut TestAppContext) {
    let dir = temp_dir("browser_pending");
    common::bracket(&dir, "shot", 3, 1_000);
    // Thumbnails reach the view only when the executor runs the bridge's pump
    // task, which this test holds back until the end.
    let (window, bridge) = open_app(cx, &dir);
    with_window(cx, window, |w, cx| {
        for n in 0..3u32 {
            assert!(w.try_find(("placeholder", n)).is_some(), "placeholder {n}");
            assert!(w.try_find(("thumb", n)).is_none());
        }
        w.click(("item", 1u32), cx);
    });
    let selected = bridge.read_with(cx, |b, _| b.library().selected_items().to_vec());
    assert_eq!(selected, [ItemId(1)]);
}

#[gpui_kit::test]
async fn error_tile_shows_badge_with_decoder_message(cx: &mut TestAppContext) {
    let dir = temp_dir("browser_error");
    common::bracket(&dir, "ok", 2, 1_000);
    let bad = dir.join("zz_bad.png");
    files::corrupt_file(&bad).unwrap();
    let (window, bridge) = open_app(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));

    let (id, message) = bridge.read_with(cx, |b, _| {
        b.library()
            .items()
            .iter()
            .find_map(|i| match &i.state {
                ItemState::Error(m) => Some((i.id, m.clone())),
                _ => None,
            })
            .expect("the corrupt file is in the error state")
    });
    assert!(!message.is_empty());
    with_window(cx, window, |w, _| {
        assert_eq!(w.find(("error", id.0)).label(), Some(message.as_str()));
    });
}

#[gpui_kit::test]
async fn empty_folder_shows_no_images_message(cx: &mut TestAppContext) {
    let dir = temp_dir("browser_empty");
    std::fs::write(dir.join("notes.txt"), "not an image").unwrap();
    let (window, _bridge) = open_app(cx, &dir);
    with_window(cx, window, |w, _| {
        assert_eq!(
            w.find("empty-message").label(),
            Some("No images in this folder")
        );
    });
}

#[gpui_kit::test]
async fn clicking_subfolder_tile_navigates(cx: &mut TestAppContext) {
    let dir = temp_dir("browser_subdir");
    common::bracket(&dir, "top", 3, 1_000);
    let sub = dir.join("inner");
    std::fs::create_dir_all(&sub).unwrap();
    common::bracket(&sub, "deep", 2, 2_000);
    let (window, bridge) = open_app(cx, &dir);
    assert_eq!(bridge.read_with(cx, |b, _| b.library().items().len()), 3);

    with_window(cx, window, |w, cx| w.click("subdir-inner", cx));
    let (names, current) = bridge.read_with(cx, |b, _| {
        (
            b.library()
                .items()
                .iter()
                .map(|i| i.file_name.clone())
                .collect::<Vec<_>>(),
            b.session().current_dir().map(|d| d.to_path_buf()),
        )
    });
    assert_eq!(names, ["deep0.png", "deep1.png"]);
    assert_eq!(current, Some(sub));
}
