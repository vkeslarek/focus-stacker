//! T68: the Frames step (WIZ-01 AC 2-4, OUT-01).

mod common;

use common::{all_frames_on, host_with_groups, open_wizard, with_window};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;

#[gpui_kit::test]
async fn frames_step_is_ready_at_once(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_frames_ready", 3, 3);
    open_wizard(cx, window, &bridge, &ids);
    // No waiting: every group already lists its frames and Next is open; there
    // is no analysis bar and the rows say nothing about classes.
    let blocked = bridge.read_with(cx, |b, _| b.session().wizard().unwrap().next_blocked());
    assert_eq!(blocked, None);
    with_window(cx, window, |w, _| {
        assert_ne!(w.find("wizard-next").disabled(), Some(true));
        for id in &ids {
            assert!(w.try_find(("analysis-progress", id.0)).is_none());
            for i in 0..3 {
                w.find(format!("frame-{}-{i}", id.0));
            }
        }
    });
}

#[gpui_kit::test]
async fn frames_step_lists_frames_with_toggles(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_frames_list", 1, 4);
    open_wizard(cx, window, &bridge, &ids);
    let group = bridge.read_with(cx, |b, _| b.session().wizard().unwrap().groups()[0].clone());
    assert_eq!(group.frames.len(), 4);
    let names: Vec<String> = bridge.read_with(cx, |b, _| {
        group
            .frames
            .iter()
            .map(|f| b.library().item(f.item).unwrap().file_name.clone())
            .collect()
    });
    with_window(cx, window, |w, _| {
        for (i, name) in names.iter().enumerate() {
            // Thumbnail, file name and a switch, all on.
            w.find(format!("frame-thumb-{}-{i}", group.id.0));
            let row = w.find(format!("frame-{}-{i}", group.id.0));
            assert_eq!(row.label(), Some(name.as_str()));
            let switch = w.find(format!("frame-toggle-{}-{i}", group.id.0));
            assert_eq!(switch.checked(), Some(true));
        }
    });

    // The switch is a control: clicking it flips the core's toggle, and back.
    with_window(cx, window, |w, cx| {
        w.click(format!("frame-toggle-{}-1", group.id.0), cx)
    });
    let now = bridge.read_with(cx, |b, _| {
        b.session().wizard().unwrap().groups()[0].frames[1].included
    });
    assert!(!now, "clicking the switch turned the frame off");
    with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(format!("frame-toggle-{}-1", group.id.0)).checked(),
            Some(false)
        );
    });
}

#[gpui_kit::test]
async fn next_disabled_with_group_message(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_frames_next", 2, 3);
    open_wizard(cx, window, &bridge, &ids);
    all_frames_on(cx, &bridge);
    let (g, name) = bridge.read_with(cx, |b, _| {
        let g = &b.session().wizard().unwrap().groups()[0];
        (g.id, g.name.clone())
    });
    let message = format!("{name} needs at least 2 frames");

    with_window(cx, window, |w, _| {
        assert_ne!(w.find("wizard-next").disabled(), Some(true));
        assert!(w.try_find("wizard-blocked").is_none());
    });

    // Leave one frame on in the first group.
    for i in [1, 2] {
        with_window(cx, window, |w, cx| {
            w.click(format!("frame-toggle-{}-{i}", g.0), cx)
        });
    }
    assert_eq!(
        bridge.read_with(cx, |b, _| b.session().wizard().unwrap().next_blocked()),
        Some(message.clone())
    );
    with_window(cx, window, |w, _| {
        assert_eq!(w.find("wizard-next").disabled(), Some(true));
        assert_eq!(w.find("wizard-blocked").label(), Some(message.as_str()));
    });

    // Back to two frames: enabled again, message gone.
    with_window(cx, window, |w, cx| {
        w.click(format!("frame-toggle-{}-1", g.0), cx)
    });
    with_window(cx, window, |w, _| {
        assert_ne!(w.find("wizard-next").disabled(), Some(true));
        assert!(w.try_find("wizard-blocked").is_none());
    });
}
