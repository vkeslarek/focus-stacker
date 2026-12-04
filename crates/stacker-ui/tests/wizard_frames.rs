//! T68: the Frames step (WIZ-01 AC 2-4, OUT-01).

mod common;

use common::{
    Host, all_frames_on, analysed, host_with_groups, open_host, open_wizard, scene_frame, settle,
    temp_dir, thumbs_settled, with_window,
};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::library::{EditOp, ItemId};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::testkit::files;
use stacker_core::wizard::AnalysisState;

#[gpui_kit::test]
async fn frames_step_shows_analysis_progress(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_frames_progress", 3, 3);
    open_wizard(cx, window, &bridge, &ids);

    // Right after opening, the groups still being analysed show their bar; the
    // last group is queued behind the others, so at least it is still running.
    let running: Vec<bool> = bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .unwrap()
            .groups()
            .iter()
            .map(|g| g.analysis != AnalysisState::Done)
            .collect()
    });
    assert!(
        *running.last().unwrap(),
        "the last group is still analysing"
    );
    with_window(cx, window, |w, _| {
        for (id, running) in ids.iter().zip(&running) {
            let found = w.try_find(("analysis-progress", id.0)).is_some();
            // The view may be one frame behind the model for groups that
            // finished a moment ago; a running group always has its bar.
            if *running {
                assert!(found, "progress element of running group {id:?}");
            }
        }
    });

    // Once everything is analysed the bars are gone.
    settle(cx, "analysis", |cx| analysed(cx, &bridge));
    with_window(cx, window, |w, _| {
        for id in &ids {
            assert!(w.try_find(("analysis-progress", id.0)).is_none());
        }
    });
}

#[gpui_kit::test]
async fn frames_step_lists_frames_with_toggles(cx: &mut TestAppContext) {
    // Three frames of one scene and one of another: the foreign frame is
    // excluded by the analysis, so the preset has an off switch.
    let dir = temp_dir("wiz_frames_list");
    for i in 0..3 {
        let path = dir.join(format!("a{i}.png"));
        files::write_image(&path, &scene_frame(7)).unwrap();
        files::set_mtime(&path, 1_000 + i).unwrap();
    }
    let foreign = dir.join("a3.png");
    files::write_image(&foreign, &scene_frame(991)).unwrap();
    files::set_mtime(&foreign, 1_003).unwrap();
    let (window, bridge) = open_host(cx, &dir, Host::new);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    bridge.update(cx, |b, cx| {
        b.edit(
            EditOp::CreateGroup {
                items: (0..4).map(ItemId).collect(),
            },
            cx,
        )
        .unwrap();
    });
    let ids = common::group_ids(cx, &bridge);
    open_wizard(cx, window, &bridge, &ids);
    settle(cx, "analysis", |cx| analysed(cx, &bridge));
    with_window(cx, window, |_, _| {});

    let group = bridge.read_with(cx, |b, _| b.session().wizard().unwrap().groups()[0].clone());
    assert_eq!(group.frames.len(), 4);
    assert!(
        group
            .frames
            .iter()
            .any(|f| f.class == Some(FrameClass::Excluded)),
        "the foreign frame is excluded by the analysis"
    );
    with_window(cx, window, |w, _| {
        for (i, frame) in group.frames.iter().enumerate() {
            let row = w.find(format!("frame-{}-{i}", group.id.0));
            let label = row.label().expect("row label").to_owned();
            let class = match frame.class.unwrap() {
                FrameClass::Included => "Included",
                FrameClass::Suspect => "Suspect",
                FrameClass::Excluded => "Excluded",
            };
            assert!(label.starts_with(class), "{label:?} starts with {class}");
            for m in &frame.deciding {
                assert!(
                    label.contains(m.metric.label()),
                    "{label:?} has {:?}",
                    m.metric
                );
            }
            let switch = w.find(format!("frame-toggle-{}-{i}", group.id.0));
            assert_eq!(
                switch.checked(),
                Some(frame.class != Some(FrameClass::Excluded))
            );
            assert_eq!(switch.checked(), Some(frame.included));
        }
    });

    // The switch is a control: clicking it flips the core's toggle.
    let excluded = group
        .frames
        .iter()
        .position(|f| f.class == Some(FrameClass::Excluded))
        .unwrap();
    with_window(cx, window, |w, cx| {
        w.click(format!("frame-toggle-{}-{excluded}", group.id.0), cx)
    });
    let now = bridge.read_with(cx, |b, _| {
        b.session().wizard().unwrap().groups()[0].frames[excluded].included
    });
    assert!(now, "clicking the switch turned the excluded frame on");
    with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(format!("frame-toggle-{}-{excluded}", group.id.0))
                .checked(),
            Some(true)
        );
    });
}

#[gpui_kit::test]
async fn next_disabled_with_group_message(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_frames_next", 2, 3);
    open_wizard(cx, window, &bridge, &ids);
    settle(cx, "analysis", |cx| analysed(cx, &bridge));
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
