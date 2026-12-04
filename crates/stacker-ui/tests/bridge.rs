//! T62: the bridge pumps core events into view updates (BROW-03, GRP-02).

mod common;

use gpui_kit::{AppContext, TestAppContext};
use stacker_core::library::ItemState;
use stacker_ui::bridge::CoreBridge;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[gpui_kit::test]
async fn bridge_pumps_core_events_into_view_updates(cx: &mut TestAppContext) {
    // Worker threads are real; the test scheduler must wait for them.
    cx.executor().allow_parking();
    let dir = common::temp_dir("bridge_pumps");
    common::bracket(&dir, "a", 3, 1_000);

    let bridge = cx.new(CoreBridge::new);
    let notifications = Rc::new(Cell::new(0usize));
    let counter = notifications.clone();
    let _observer = cx.update(|cx| cx.observe(&bridge, move |_, _| counter.set(counter.get() + 1)));

    bridge.update(cx, |bridge, cx| {
        bridge.open_dir(&dir, cx);
    });
    cx.run_until_parked();
    let after_open = notifications.get();

    // The test never calls `pump`: only the bridge's foreground task does.
    let start = Instant::now();
    let ready = |cx: &mut TestAppContext| {
        bridge.read_with(cx, |bridge, _| {
            let items = bridge.library().items();
            items.len() == 3 && items.iter().all(|i| matches!(i.state, ItemState::Ready(_)))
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
    assert!(
        notifications.get() > after_open,
        "the observing view was not notified by the pump"
    );
}
