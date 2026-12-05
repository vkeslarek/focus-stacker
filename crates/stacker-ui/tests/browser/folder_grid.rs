//! T49: the folder grid (SCRB-01, Browser AC 1 and 24).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, ElementId, IntoElement, TestAppContext, px};
use stacker_core::api::Command;
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::FolderGrid;
use stacker_ui_fixtures::{CommandRecorder, WidgetProbe};
use ui_kit::TileGridState;

/// A folder tile sends the command that opens its folder.
#[gpui_kit::test]
fn folder_tile_opens_subfolder(cx: &mut TestAppContext) {
    let (dispatch, log) = CommandRecorder::recording();
    // Empty draws its one subfolder tile (RAW, 48 photos); Main draws "stacked".
    let folders = fixture(Artboard::Empty).browser.folders;
    assert_eq!(folders.len(), 1);
    let state = TileGridState::new();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 300.0, move |_, _| {
        FolderGrid::new(&folders, &state, px(1224.0), dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let tile = window.find(("folder", 0usize));
        assert_eq!(tile.label(), Some("RAW"));
        assert_eq!(
            window
                .find((ElementId::from(("folder", 0usize)), "meta"))
                .label(),
            Some("48 photos")
        );
        window.click(("folder", 0usize), cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::OpenSubfolder("RAW".into())]);
}
