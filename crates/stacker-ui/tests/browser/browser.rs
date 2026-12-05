//! T56: the browser screen (SCRB-01, SCRB-02, SCRB-03). Ported from the
//! browser view's tests: same names and outcomes, now through `AppShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::api::{Command, GroupId, ItemId, SectionKey, TileState};
use stacker_core::testkit::files;
use stacker_ui_fixtures::{
    CommandRecorder, ProbeWindow, ShellHarness, SyntheticFolder, TemporaryFolder, WidgetProbe,
};
use std::time::Duration;
use ui_kit::components::tooltip::{TOOLTIP_BODY_ID, TOOLTIP_TITLE_ID};

fn names(view: &stacker_core::api::BrowserView) -> Vec<String> {
    view.sections
        .iter()
        .flat_map(|s| s.tiles.iter().map(|t| t.name.clone()))
        .collect()
}

#[gpui_kit::test]
async fn browser_tile_shows_thumbnail_and_file_name(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_tiles");
    SyntheticFolder::write_bracket(&dir, "shot", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });

    let shown = names(&ShellHarness::browser_view(cx, &shell));
    assert_eq!(shown, ["shot0.png", "shot1.png", "shot2.png"]);
    ShellHarness::with_window(cx, window, |w, _| {
        for (n, name) in shown.iter().enumerate() {
            let tile = w.find(("item", n as u32));
            assert_eq!(tile.label(), Some(name.as_str()));
            // A loaded tile has its image area and no skeleton.
            assert!(
                w.try_find(ProbeWindow::at_element(("item", n as u32), "image"))
                    .is_some()
            );
            assert!(
                w.try_find(ProbeWindow::at_element(("item", n as u32), "skeleton"))
                    .is_none()
            );
        }
    });
}

#[gpui_kit::test]
async fn pending_tiles_show_placeholder_and_window_handles_clicks(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_pending");
    SyntheticFolder::write_bracket(&dir, "shot", 3, 1_000);
    // Thumbnails reach the view only when the executor runs the core's pump
    // task, which this test holds back until the end.
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::with_window(cx, window, |w, cx| {
        for n in 0..3u32 {
            assert!(
                w.try_find(ProbeWindow::at_element(("item", n), "skeleton"))
                    .is_some(),
                "placeholder {n}"
            );
        }
        w.click(("item", 1u32), cx);
    });
    let selected: Vec<_> = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|s| s.tiles.iter().filter(|t| t.selected).map(|t| t.item))
        .collect();
    assert_eq!(selected, [ItemId(1)]);
}

#[gpui_kit::test]
async fn error_tile_shows_badge_with_decoder_message(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_error");
    SyntheticFolder::write_bracket(&dir, "ok", 2, 1_000);
    files::corrupt_file(&dir.join("zz_bad.png")).unwrap();
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });

    let (id, message) = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|s| &s.tiles)
        .find_map(|t| match &t.state {
            TileState::Error { message, .. } => Some((t.item, message.clone())),
            _ => None,
        })
        .expect("the corrupt file is in the error state");
    assert!(!message.is_empty());
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(w.find(("item", id.0)).label(), Some("zz_bad.png"));
        assert!(
            w.try_find(ProbeWindow::at_element(("item", id.0), "badge"))
                .is_some()
        );
    });
}

#[gpui_kit::test]
async fn decode_error_tile_shows_tooltip(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_tooltip");
    SyntheticFolder::write_bracket(&dir, "ok", 2, 1_000);
    files::corrupt_file(&dir.join("zz_bad.png")).unwrap();
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    let (id, message) = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|s| &s.tiles)
        .find_map(|t| match &t.state {
            TileState::Error { message, .. } => Some((t.item, message.clone())),
            _ => None,
        })
        .expect("the corrupt file is in the error state");

    ShellHarness::with_window(cx, window, |w, cx| w.hover(("item", id.0), cx));
    cx.executor().advance_clock(Duration::from_millis(800));
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(TOOLTIP_TITLE_ID).label(),
            Some("Couldn't decode zz_bad.png")
        );
        assert_eq!(w.find(TOOLTIP_BODY_ID).label(), Some(message.as_str()));
    });
}

#[gpui_kit::test]
async fn empty_folder_shows_no_images_message(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_empty");
    std::fs::write(dir.join("notes.txt"), "not an image").unwrap();
    let (window, _shell) = ShellHarness::open(cx, &dir);
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(ProbeWindow::at_element("empty", "title")).label(),
            Some("No images in this folder")
        );
    });
}

#[gpui_kit::test]
async fn clicking_subfolder_tile_navigates(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_subdir");
    SyntheticFolder::write_bracket(&dir, "top", 3, 1_000);
    let sub = dir.join("inner");
    std::fs::create_dir_all(&sub).unwrap();
    SyntheticFolder::write_bracket(&sub, "deep", 2, 2_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    assert_eq!(names(&ShellHarness::browser_view(cx, &shell)).len(), 3);

    ShellHarness::with_window(cx, window, |w, cx| w.click(("folder", 0usize), cx));
    let view = ShellHarness::browser_view(cx, &shell);
    assert_eq!(names(&view), ["deep0.png", "deep1.png"]);
    let current = view
        .toolbar
        .crumbs
        .iter()
        .find(|c| c.current)
        .map(|c| c.path.clone());
    assert_eq!(current, Some(sub));
}

#[gpui_kit::test]
async fn browser_screen_shows_toolbar_tiles_sections_and_bars(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_screen");
    SyntheticFolder::write_bracket(&dir, "f", 6, 1_000);
    std::fs::create_dir_all(dir.join("inner")).unwrap();
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::group_items(cx, &shell, 0, 2);
    // Select two ungrouped frames: the selection bar floats over the content.
    for (item, mode) in [
        (4, stacker_core::api::SelectMode::Single),
        (5, stacker_core::api::SelectMode::Toggle),
    ] {
        ShellHarness::command(
            cx,
            &shell,
            Command::SelectItem {
                item: ItemId(item),
                mode,
            },
        )
        .unwrap();
    }
    let view = ShellHarness::browser_view(cx, &shell);
    let group = ShellHarness::group_ids(&view)[0];

    ShellHarness::with_window(cx, window, |w, _| {
        // The toolbar, the subfolder tile, a section per group and Ungrouped.
        assert!(w.try_find("toolbar").is_some());
        assert!(w.try_find("group-automatically").is_some());
        assert_eq!(w.find(("folder", 0usize)).label(), Some("inner"));
        assert!(w.try_find(("group", group.0)).is_some());
        assert!(w.try_find("ungrouped").is_some());
        // The tiles of both sections.
        for n in [0u32, 1, 2, 3, 4, 5] {
            assert!(w.try_find(("item", n)).is_some(), "tile {n}");
        }
        // The floating selection bar and the status bar with its slider label.
        assert_eq!(
            w.find(ProbeWindow::at_element("selection-bar", "label"))
                .label(),
            Some("2 frames selected")
        );
        assert!(w.try_find("status").is_some());
        assert_eq!(
            w.find("status-summary").label(),
            Some(view.status.summary.as_str())
        );
        // No batch runs, so no batch strip.
        assert!(w.try_find("batch-bar").is_none());
    });
    assert!(matches!(
        view.sections[0].key,
        SectionKey::Group(GroupId(_))
    ));
}

#[gpui_kit::test]
async fn folder_error_alert_shown(cx: &mut TestAppContext) {
    let dir = TemporaryFolder::create("browser_alert");
    SyntheticFolder::write_bracket(&dir, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &dir);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("folder-alert").is_none());
    });

    // A folder that cannot be opened: an alert names it, the listing stays.
    assert!(ShellHarness::command(cx, &shell, Command::OpenFolder(dir.join("nope"))).is_err());
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(w.find("folder-alert").label(), Some("Couldn't open nope"));
        assert!(w.try_find(("item", 0u32)).is_some());
    });
    assert_eq!(names(&ShellHarness::browser_view(cx, &shell)).len(), 3);
}

#[gpui_kit::test]
fn browser_screen_draws_drag_ghost_and_drop_hint(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, IntoElement as _, point, px};
    use stacker_core::api::GroupId as G;
    use stacker_ui::fixtures::{Artboard, fixture};
    use stacker_ui::screens::{BrowserScreen, BrowserState, DragState};
    use std::cell::RefCell;
    use std::rc::Rc;

    // The Drag artboard: two frames dragged over Group 2.
    let f = fixture(Artboard::Drag);
    let preview = f.drag.clone().expect("a drag preview");
    let state: Rc<RefCell<Option<BrowserState>>> = Rc::default();
    let (dispatch, _log) = CommandRecorder::recording();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 900.0, move |window, cx| {
        let mut slot = state.borrow_mut();
        let shared = slot.get_or_insert_with(|| {
            BrowserState::new(&f.browser.status, dispatch.clone(), window, cx)
        });
        let drag = DragState {
            preview: preview.clone(),
            group: G(2),
            position: point(px(600.0), px(300.0)),
        };
        BrowserScreen::new(&f.browser, shared, Rc::new(|_, _| None), dispatch.clone())
            .drag(Some(&drag))
            .into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(ProbeWindow::at_element(
                ProbeWindow::at_element(("group", 2u32), "header"),
                "drop-hint"
            ))
            .label(),
            Some("Drop to add 2 frames to Group 2")
        );
        assert!(
            w.try_find(ProbeWindow::at_element(
                ProbeWindow::at_element(("group", 1u32), "header"),
                "drop-hint"
            ))
            .is_none()
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("drag-ghost", "count"))
                .label(),
            Some("2")
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("drag-ghost", "caption"))
                .label(),
            Some("Move 2 frames to Group 2")
        );
    })
    .unwrap();
}
