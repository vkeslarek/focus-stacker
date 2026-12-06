//! T56: the browser screen (SCRB-01, SCRB-02, SCRB-03). Ported from the
//! browser view's tests: same names and outcomes, now through `AppShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::api::{Command, GroupId, ItemId, SectionKey, TileState};
use stacker_core::testkit::files::TestFiles;
use stacker_ui_fixtures::{
    CommandRecorder, ProbeWindow, ShellHarness, SyntheticFolder, TemporaryFolder, WidgetProbe,
};
use std::time::Duration;
use ui_kit::components::tooltip::{TOOLTIP_BODY_ID, TOOLTIP_TITLE_ID};

/// The tile names of a browser view.
struct TileNames;

impl TileNames {
    /// The names of the tiles of `view`, in section order.
    fn of(view: &stacker_core::api::BrowserView) -> Vec<String> {
        view.sections
            .iter()
            .flat_map(|section| section.tiles.iter().map(|tile| tile.name.clone()))
            .collect()
    }
}

/// A ready tile shows its thumbnail and file name, and no skeleton.
#[gpui_kit::test]
async fn browser_tile_shows_thumbnail_and_file_name(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_tiles");
    SyntheticFolder::write_bracket(&folder, "shot", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });

    let shown = TileNames::of(&ShellHarness::browser_view(cx, &shell));
    assert_eq!(shown, ["shot0.png", "shot1.png", "shot2.png"]);
    ShellHarness::with_window(cx, window, |window, _| {
        for (position, name) in shown.iter().enumerate() {
            let tile = window.find(("item", position as u32));
            assert_eq!(tile.label(), Some(name.as_str()));
            // A loaded tile has its image area and no skeleton.
            assert!(
                window
                    .try_find(ProbeWindow::at_element(("item", position as u32), "image"))
                    .is_some()
            );
            assert!(
                window
                    .try_find(ProbeWindow::at_element(
                        ("item", position as u32),
                        "skeleton"
                    ))
                    .is_none()
            );
        }
    });
}

/// Tiles still loading show a placeholder, and the window handles clicks on them.
#[gpui_kit::test]
async fn pending_tiles_show_placeholder_and_window_handles_clicks(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_pending");
    SyntheticFolder::write_bracket(&folder, "shot", 3, 1_000);
    // Thumbnails reach the view only when the executor runs the core's pump
    // task, which this test holds back until the end.
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::with_window(cx, window, |window, cx| {
        for position in 0..3u32 {
            assert!(
                window
                    .try_find(ProbeWindow::at_element(("item", position), "skeleton"))
                    .is_some(),
                "placeholder {position}"
            );
        }
        window.click(("item", 1u32), cx);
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
    assert_eq!(selected, [ItemId(1)]);
}

/// A tile whose file does not decode shows an error badge with the decoder's message.
#[gpui_kit::test]
async fn error_tile_shows_badge_with_decoder_message(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_error");
    SyntheticFolder::write_bracket(&folder, "ok", 2, 1_000);
    TestFiles::corrupt_file(&folder.join("zz_bad.png")).unwrap();
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });

    let (id, message) = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|section| &section.tiles)
        .find_map(|tile| match &tile.state {
            TileState::Error { message, .. } => Some((tile.item, message.clone())),
            _ => None,
        })
        .expect("the corrupt file is in the error state");
    assert!(!message.is_empty());
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(window.find(("item", id.0)).label(), Some("zz_bad.png"));
        assert!(
            window
                .try_find(ProbeWindow::at_element(("item", id.0), "badge"))
                .is_some()
        );
    });
}

/// An error tile shows its tooltip with the title and the decoder's message.
#[gpui_kit::test]
async fn decode_error_tile_shows_tooltip(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_tooltip");
    SyntheticFolder::write_bracket(&folder, "ok", 2, 1_000);
    TestFiles::corrupt_file(&folder.join("zz_bad.png")).unwrap();
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    let (id, message) = ShellHarness::browser_view(cx, &shell)
        .sections
        .iter()
        .flat_map(|section| &section.tiles)
        .find_map(|tile| match &tile.state {
            TileState::Error { message, .. } => Some((tile.item, message.clone())),
            _ => None,
        })
        .expect("the corrupt file is in the error state");

    ShellHarness::with_window(cx, window, |window, cx| window.hover(("item", id.0), cx));
    cx.executor().advance_clock(Duration::from_millis(800));
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window.find(TOOLTIP_TITLE_ID).label(),
            Some("Couldn't decode zz_bad.png")
        );
        assert_eq!(window.find(TOOLTIP_BODY_ID).label(), Some(message.as_str()));
    });
}

/// A folder without images shows the no-images message.
#[gpui_kit::test]
async fn empty_folder_shows_no_images_message(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_empty");
    std::fs::write(folder.join("notes.txt"), "not an image").unwrap();
    let (window, _shell) = ShellHarness::open(cx, &folder);
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(ProbeWindow::at_element("empty", "title"))
                .label(),
            Some("No images in this folder")
        );
    });
}

/// Clicking a subfolder tile opens that folder.
#[gpui_kit::test]
async fn clicking_subfolder_tile_navigates(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_subdir");
    SyntheticFolder::write_bracket(&folder, "top", 3, 1_000);
    let subfolder = folder.join("inner");
    std::fs::create_dir_all(&subfolder).unwrap();
    SyntheticFolder::write_bracket(&subfolder, "deep", 2, 2_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    assert_eq!(
        TileNames::of(&ShellHarness::browser_view(cx, &shell)).len(),
        3
    );

    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(("folder", 0usize), cx)
    });
    let view = ShellHarness::browser_view(cx, &shell);
    assert_eq!(TileNames::of(&view), ["deep0.png", "deep1.png"]);
    let current = view
        .toolbar
        .crumbs
        .iter()
        .find(|crumb| crumb.current)
        .map(|crumb| crumb.path.clone());
    assert_eq!(current, Some(subfolder));
}

/// The browser screen shows the toolbar, the tiles, the sections and the bars.
#[gpui_kit::test]
async fn browser_screen_shows_toolbar_tiles_sections_and_bars(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_screen");
    SyntheticFolder::write_bracket(&folder, "f", 6, 1_000);
    std::fs::create_dir_all(folder.join("inner")).unwrap();
    let (window, shell) = ShellHarness::open(cx, &folder);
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

    ShellHarness::with_window(cx, window, |window, _| {
        // The toolbar, the subfolder tile, a section per group and Ungrouped.
        assert!(window.try_find("toolbar").is_some());
        assert!(window.try_find("group-automatically").is_some());
        assert_eq!(window.find(("folder", 0usize)).label(), Some("inner"));
        assert!(window.try_find(("group", group.0)).is_some());
        assert!(window.try_find("ungrouped").is_some());
        // The tiles of both sections.
        for position in [0u32, 1, 2, 3, 4, 5] {
            assert!(
                window.try_find(("item", position)).is_some(),
                "tile {position}"
            );
        }
        // The floating selection bar and the status bar with its slider label.
        assert_eq!(
            window
                .find(ProbeWindow::at_element("selection-bar", "label"))
                .label(),
            Some("2 frames selected")
        );
        assert!(window.try_find("status").is_some());
        assert_eq!(
            window.find("status-summary").label(),
            Some(view.status.summary.as_str())
        );
        // No batch runs, so no batch strip.
        assert!(window.try_find("batch-bar").is_none());
    });
    assert!(matches!(
        view.sections[0].key,
        SectionKey::Group(GroupId(_))
    ));
}

/// A folder that cannot be listed shows its error alert.
#[gpui_kit::test]
async fn folder_error_alert_shown(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("browser_alert");
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("folder-alert").is_none());
    });

    // A folder that cannot be opened: an alert names it, the listing stays.
    assert!(ShellHarness::command(cx, &shell, Command::OpenFolder(folder.join("nope"))).is_err());
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window.find("folder-alert").label(),
            Some("Couldn't open nope")
        );
        assert!(window.try_find(("item", 0u32)).is_some());
    });
    assert_eq!(
        TileNames::of(&ShellHarness::browser_view(cx, &shell)).len(),
        3
    );
}

/// The browser screen draws the drag ghost and the drop hint from the Drag fixture.
#[gpui_kit::test]
fn browser_screen_draws_drag_ghost_and_drop_hint(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, IntoElement as _, point, px};
    use stacker_core::api::GroupId as G;
    use stacker_ui::fixtures::{Artboard, fixture};
    use stacker_ui::screens::{BrowserScreen, BrowserState, DragState};
    use std::cell::RefCell;
    use std::rc::Rc;

    // The Drag artboard: two frames dragged over Group 2.
    let drag_fixture = fixture(Artboard::Drag);
    let preview = drag_fixture.drag.clone().expect("a drag preview");
    let state: Rc<RefCell<Option<BrowserState>>> = Rc::default();
    let (dispatch, _log) = CommandRecorder::recording();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 900.0, move |window, cx| {
        let mut slot = state.borrow_mut();
        let shared = slot.get_or_insert_with(|| {
            BrowserState::new(&drag_fixture.browser.status, dispatch.clone(), window, cx)
        });
        let drag = DragState {
            preview: preview.clone(),
            group: G(2),
            position: point(px(600.0), px(300.0)),
        };
        BrowserScreen::new(
            &drag_fixture.browser,
            shared,
            Rc::new(|_, _| None),
            dispatch.clone(),
        )
        .drag(Some(&drag))
        .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find(ProbeWindow::at_element(
                    ProbeWindow::at_element(("group", 2u32), "header"),
                    "drop-hint"
                ))
                .label(),
            Some("Drop to add 2 frames to Group 2")
        );
        assert!(
            window
                .try_find(ProbeWindow::at_element(
                    ProbeWindow::at_element(("group", 1u32), "header"),
                    "drop-hint"
                ))
                .is_none()
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element("drag-ghost", "count"))
                .label(),
            Some("2")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element("drag-ghost", "caption"))
                .label(),
            Some("Move 2 frames to Group 2")
        );
    })
    .unwrap();
}
