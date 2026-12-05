//! T42: the handle pumps core events into view updates (API AC 3, Migration AC 3).

use gpui_kit::{AppContext, TestAppContext};
use stacker_core::api::{Command, TileState};
use stacker_ui::core_handle::{CoreChanged, CoreHandle};
use stacker_ui_fixtures::{SyntheticFolder, TemporaryFolder};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The core handle pumps worker events into view updates and announces each change.
#[gpui_kit::test]
async fn core_handle_pump_updates_views(cx: &mut TestAppContext) {
    // Worker threads are real; the test scheduler must wait for them.
    cx.executor().allow_parking();
    let folder = TemporaryFolder::create("core_handle_pump");
    SyntheticFolder::write_bracket(&folder, "a", 3, 1_000);

    let handle = cx.new(CoreHandle::new);
    let changes = Rc::new(Cell::new(0usize));
    let counter = changes.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&handle, move |_, _: &CoreChanged, _| {
            counter.set(counter.get() + 1)
        })
    });

    handle.update(cx, |handle, cx| {
        handle
            .execute(Command::OpenFolder(folder.clone()), cx)
            .expect("the folder opens");
    });
    // Counted before the executor runs: on a fast machine the worker can post
    // the thumbnails, and the pump announce them, inside `run_until_parked`.
    let after_open = changes.get();
    assert!(after_open >= 1, "execute announces its change");
    cx.run_until_parked();

    // The test never pumps: only the handle's foreground task does.
    let start = Instant::now();
    let ready = |cx: &mut TestAppContext| {
        handle.update(cx, |handle, _| {
            let tiles: Vec<_> = handle
                .browser()
                .sections
                .iter()
                .flat_map(|section| section.tiles.iter())
                .map(|tile| tile.state.clone())
                .collect();
            tiles.len() == 3 && tiles.iter().all(|state| *state == TileState::Ready)
        })
    };
    while !ready(cx) {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "thumbnails never arrived"
        );
        std::thread::sleep(Duration::from_millis(5));
        cx.run_until_parked();
    }
    assert!(changes.get() > after_open, "the pump announced the change");

    // A ready tile has its gpui image, converted once.
    handle.update(cx, |handle, _| {
        let item = handle.browser().sections[0].tiles[0].item;
        let first_image = handle.image(item).expect("a ready thumbnail has an image");
        let second_image = handle.image(item).unwrap();
        assert!(std::sync::Arc::ptr_eq(&first_image, &second_image));
    });
}
