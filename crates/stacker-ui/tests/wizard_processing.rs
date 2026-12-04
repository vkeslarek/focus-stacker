//! T70: the Processing step on small synthetic stacks (WIZ-01 AC 7, 9; STK-01).

mod common;

use common::{
    Host, all_frames_on, group_ids, open_host, open_wizard, settle, temp_dir, thumbs_settled,
    with_window,
};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use stacker_core::align::model::Transform;
use stacker_core::image::Size;
use stacker_core::library::{EditOp, GroupId, ItemId};
use stacker_core::stack::batch::GroupRunState;
use stacker_core::testkit::files;
use stacker_core::testkit::scene::{Scene, render};
use stacker_ui::bridge::CoreBridge;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const FRAMES: usize = 4;

/// `groups` brackets of four 480 x 320 frames in a temp folder, one library
/// group each, the wizard open on all of them and on the Method step.
fn setup(
    cx: &mut TestAppContext,
    name: &str,
    groups: usize,
    corrupt: Option<usize>,
) -> (AnyWindowHandle, Entity<CoreBridge>, PathBuf, Vec<GroupId>) {
    let dir = temp_dir(name);
    let frame = render(
        &Scene::new(7),
        Size {
            width: 480,
            height: 320,
        },
        &Transform::identity(),
    );
    for g in 0..groups {
        for i in 0..FRAMES {
            let path = dir.join(format!("g{g}_{i}.png"));
            files::write_image(&path, &frame).unwrap();
            files::set_mtime(&path, 1_000 * (g as i64 + 1) + i as i64).unwrap();
        }
    }
    let (window, bridge) = open_host(cx, &dir, Host::new);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    for g in 0..groups {
        let items = (0..FRAMES)
            .map(|i| ItemId((g * FRAMES + i) as u32))
            .collect();
        bridge.update(cx, |b, cx| {
            b.edit(EditOp::CreateGroup { items }, cx).unwrap();
        });
    }
    let ids = group_ids(cx, &bridge);
    // The files of this group stop decoding once the thumbnails are in: the
    // analysis flags them and the test switches them on again, so the batch
    // is what meets the error.
    for i in 0..FRAMES {
        if let Some(g) = corrupt {
            std::fs::write(dir.join(format!("g{g}_{i}.png")), b"not an image at all").unwrap();
        }
    }
    open_wizard(cx, window, &bridge, &ids);
    all_frames_on(cx, &bridge);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    (window, bridge, dir, ids)
}

fn finished(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) -> bool {
    bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .and_then(|w| w.batch())
            .is_some_and(|b| b.finished())
    })
}

fn state_label(cx: &mut TestAppContext, window: AnyWindowHandle, g: GroupId) -> String {
    with_window(cx, window, |w, _| {
        w.find(("batch-state", g.0)).label().unwrap().to_owned()
    })
}

fn tiffs(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("tif" | "tiff")
            ) {
                found.push(path);
            }
        }
    }
    found
}

#[gpui_kit::test]
async fn processing_step_lists_group_states_and_progress(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = setup(cx, "wiz_proc_states", 2, None);
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));

    let mut seen: Vec<BTreeSet<String>> = vec![BTreeSet::new(); ids.len()];
    let mut progress_seen = false;
    let record =
        |cx: &mut TestAppContext, seen: &mut Vec<BTreeSet<String>>, progress: &mut bool| {
            with_window(cx, window, |w, _| {
                for (set, g) in seen.iter_mut().zip(&ids) {
                    // Every row carries the group's name and its state.
                    assert!(w.try_find(("batch-name", g.0)).is_some());
                    set.insert(w.find(("batch-state", g.0)).label().unwrap().to_owned());
                    *progress |= w.try_find(("batch-progress", g.0)).is_some();
                }
            });
        };
    // Right after Start every group is queued: the core has not reported yet.
    record(cx, &mut seen, &mut progress_seen);
    for set in &seen {
        assert_eq!(set.iter().collect::<Vec<_>>(), ["queued"]);
    }
    settle(cx, "batch", |cx| {
        record(cx, &mut seen, &mut progress_seen);
        finished(cx, &bridge)
    });
    record(cx, &mut seen, &mut progress_seen);

    assert!(progress_seen, "a running group shows its progress bar");
    for (set, g) in seen.iter().zip(&ids) {
        assert!(set.contains("queued"), "{g:?} was queued: {set:?}");
        assert!(
            set.contains("aligning") || set.contains("fusing"),
            "{g:?} was aligning or fusing: {set:?}"
        );
        assert!(
            set.iter().any(|l| l.starts_with("done: ")),
            "{g:?} ended done: {set:?}"
        );
    }
    with_window(cx, window, |w, _| {
        for g in &ids {
            assert!(w.try_find(("batch-progress", g.0)).is_none());
        }
    });
}

#[gpui_kit::test]
async fn processing_step_shows_final_states_outliers_and_close(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = setup(cx, "wiz_proc_final", 4, Some(1));
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-close").is_none(), "batch not finished");
    });

    // Cancel once the failing group has been reported.
    settle(cx, "second group final", |cx| {
        bridge.read_with(cx, |b, _| {
            b.session().wizard().unwrap().batch().unwrap().groups[1]
                .state
                .is_final()
        })
    });
    if !finished(cx, &bridge) {
        with_window(cx, window, |w, _| {
            assert!(w.try_find("wizard-close").is_none(), "batch still running");
        });
        with_window(cx, window, |w, cx| w.click("wizard-cancel", cx));
    }
    settle(cx, "batch", |cx| finished(cx, &bridge));

    let runs = bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .unwrap()
            .batch()
            .unwrap()
            .groups
            .clone()
    });
    // A done group shows its output path, a failed one its reason, a
    // cancelled one `cancelled`.
    let GroupRunState::Done { output } = &runs[0].state else {
        panic!("first group is done: {:?}", runs[0].state);
    };
    assert!(output.exists());
    let GroupRunState::Failed { reason } = &runs[1].state else {
        panic!("second group failed: {:?}", runs[1].state);
    };
    assert!(!reason.is_empty());
    assert_eq!(runs[3].state, GroupRunState::Cancelled);

    with_window(cx, window, |_, _| {});
    let done_label = state_label(cx, window, ids[0]);
    assert!(
        done_label.contains(&output.display().to_string()),
        "{done_label}"
    );
    let failed_label = state_label(cx, window, ids[1]);
    assert!(failed_label.contains(reason.as_str()), "{failed_label}");
    assert_eq!(state_label(cx, window, ids[3]), "cancelled");

    // Neither a clean, a failed nor a cancelled group lists outliers.
    with_window(cx, window, |w, _| {
        for g in &ids {
            assert!(w.try_find(format!("outliers-{}", g.0)).is_none());
        }
    });

    // Close appears only now and closes the wizard.
    with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-close").is_some());
        assert!(w.try_find("wizard-cancel").is_none());
    });
    with_window(cx, window, |w, cx| w.click("wizard-close", cx));
    settle(cx, "dialog closed", |cx| {
        with_window(cx, window, |w, _| w.try_find("wizard-dialog").is_none())
    });
    assert!(bridge.read_with(cx, |b, _| b.session().wizard().is_none()));
}

#[gpui_kit::test]
async fn cancel_button_cancels_batch(cx: &mut TestAppContext) {
    let (window, bridge, dir, _ids) = setup(cx, "wiz_proc_cancel", 6, None);
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    with_window(cx, window, |w, cx| w.click("wizard-cancel", cx));
    settle(cx, "batch", |cx| finished(cx, &bridge));

    let runs = bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .unwrap()
            .batch()
            .unwrap()
            .groups
            .clone()
    });
    assert!(
        runs.iter().any(|r| r.state == GroupRunState::Cancelled),
        "some group is cancelled: {:?}",
        runs.iter().map(|r| &r.state).collect::<Vec<_>>()
    );
    assert_eq!(runs.last().unwrap().state, GroupRunState::Cancelled);
    // No partial file: the only TIFFs are those of groups that finished.
    let done = runs
        .iter()
        .filter(|r| matches!(r.state, GroupRunState::Done { .. }))
        .count();
    assert_eq!(tiffs(&dir).len(), done);
    // The batch is over, so the wizard can be closed.
    with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-close").is_some());
    });
}

/// Six frames of 2000 x 1333 with a region of frame 3 displaced, written as
/// TIFFs; one library group, the wizard open on the Method step.
fn outlier_setup(
    cx: &mut TestAppContext,
    name: &str,
) -> (AnyWindowHandle, Entity<CoreBridge>, PathBuf, GroupId) {
    use stacker_core::testkit::fabricate::displace_region;
    use stacker_core::testkit::synth::{BandLayout, StackSpec, build_stack};
    let centre = Transform::translation(1000.0, 666.5);
    let transforms = (0..6)
        .map(|k| {
            let f = k as f64 / 5.0;
            Transform::translation(30.0 * f, -24.0 * f)
                .compose(&centre)
                .compose(&Transform::similarity(
                    1.0 + 0.03 * f,
                    (0.6 * f).to_radians(),
                    0.0,
                    0.0,
                ))
                .compose(&centre.inverse())
        })
        .collect();
    let mut stack = build_stack(&StackSpec {
        size: Size {
            width: 2000,
            height: 1333,
        },
        frames: 6,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms,
        seed: 5,
    });
    stack.frames[3].image =
        std::sync::Arc::new(displace_region(&stack.frames[3].image, 0.10, 40, 0));
    let dir = temp_dir(name);
    for (k, f) in stack.frames.iter().enumerate() {
        let path = dir.join(format!("a_{k:02}.tif"));
        files::write_tiff(&path, &f.image, true, None).unwrap();
        files::set_mtime(&path, 1_000 + k as i64).unwrap();
    }
    let (window, bridge) = open_host(cx, &dir, Host::new);
    settle(cx, "thumbnails", |cx| thumbs_settled(cx, &bridge));
    bridge.update(cx, |b, cx| {
        b.edit(
            EditOp::CreateGroup {
                items: (0..6).map(ItemId).collect(),
            },
            cx,
        )
        .unwrap();
    });
    let ids = group_ids(cx, &bridge);
    open_wizard(cx, window, &bridge, &ids);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    (window, bridge, dir, ids[0])
}

#[gpui_kit::test]
async fn processing_step_reinclude_refuses_group(cx: &mut TestAppContext) {
    let (window, bridge, dir, g) = outlier_setup(cx, "wiz_proc_refuse");
    with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    settle(cx, "batch", |cx| finished(cx, &bridge));
    with_window(cx, window, |_, _| {});

    // The displaced frame is listed with its class and metrics, off.
    let id = |s: &str| format!("{s}-{}-0", g.0);
    let GroupRunState::Done { output } = bridge.read_with(cx, |b, _| {
        b.session().wizard().unwrap().batch().unwrap().groups[0]
            .state
            .clone()
    }) else {
        panic!("the group is done");
    };
    with_window(cx, window, |w, _| {
        let label = w.find(id("outlier")).label().unwrap().to_owned();
        assert!(label.starts_with("a_03.tif: Excluded"), "{label}");
        assert_eq!(w.find(id("reinclude")).checked(), Some(false));
        assert!(w.try_find(format!("outlier-{}-1", g.0)).is_none());
    });
    let before = std::fs::read(&output).unwrap();

    // Switching it on and pressing Re-fuse fuses again, overwriting the TIFF.
    with_window(cx, window, |w, cx| w.click(id("reinclude"), cx));
    with_window(cx, window, |w, _| {
        assert_eq!(w.find(id("reinclude")).checked(), Some(true));
    });
    with_window(cx, window, |w, cx| w.click(format!("refuse-{}", g.0), cx));
    settle(cx, "re-fuse", |cx| {
        finished(cx, &bridge) && std::fs::read(&output).is_ok_and(|now| now != before)
    });
    let state = bridge.read_with(cx, |b, _| {
        b.session().wizard().unwrap().batch().unwrap().groups[0]
            .state
            .clone()
    });
    assert_eq!(
        state,
        GroupRunState::Done {
            output: output.clone()
        }
    );
    let outputs: Vec<_> = tiffs(&dir)
        .into_iter()
        .filter(|p| p.parent() == output.parent())
        .collect();
    assert_eq!(
        outputs,
        vec![output.clone()],
        "the same file, not a second one"
    );
    // The frame stays listed, now on; Close still closes.
    with_window(cx, window, |w, _| {
        assert_eq!(w.find(id("reinclude")).checked(), Some(true));
        assert!(w.try_find("wizard-close").is_some());
    });
}
