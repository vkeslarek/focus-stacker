//! The wizard state machine, driven with fabricated batch events (WIZ-01,
//! OUT-01). No pixels are involved.

use stacker_core::align::model::TransformMode;
use stacker_core::api::view::FramesOp;
use stacker_core::library::{GroupId, ItemId};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::outlier::{FrameAnalysis, GroupAnalysis, Level, Metric, MetricValue};
use stacker_core::stack::batch::{BatchEvent, GroupRunState};
use stacker_core::stack::settings::{MethodChoice, StackSettings};
use stacker_core::wizard::{Step, Wizard, WizardError, WizardGroupInput};
use std::path::PathBuf;

fn input(id: u32, name: &str, items: &[u32]) -> WizardGroupInput {
    WizardGroupInput {
        id: GroupId(id),
        name: name.to_owned(),
        items: items.iter().map(|&i| ItemId(i)).collect(),
    }
}

fn two_groups() -> Wizard {
    Wizard::open(vec![
        input(1, "Group 1", &[0, 1, 2, 3]),
        input(2, "Group 2", &[4, 5, 6]),
    ])
}

fn metric(value: f32, level: Level) -> MetricValue {
    MetricValue {
        metric: Metric::Zncc,
        value,
        level,
    }
}

/// What processing reports once a group is classified.
fn classified(group: u32, classes: &[FrameClass]) -> BatchEvent {
    BatchEvent::Classified {
        group: GroupId(group),
        analysis: GroupAnalysis {
            frames: classes
                .iter()
                .map(|&class| FrameAnalysis {
                    class,
                    deciding: match class {
                        FrameClass::Included => vec![],
                        FrameClass::Suspect => vec![metric(0.95, Level::Suspect)],
                        FrameClass::Excluded => vec![metric(0.5, Level::Exclude)],
                    },
                    decode_error: None,
                })
                .collect(),
            links: vec![],
        },
    }
}

use FrameClass::{Excluded, Included, Suspect};

/// The wizard as it opens: every frame on, nothing analysed.
fn analysed() -> Wizard {
    two_groups()
}

fn on(w: &Wizard, group: u32) -> Vec<bool> {
    w.groups()
        .iter()
        .find(|g| g.id == GroupId(group))
        .unwrap()
        .frames
        .iter()
        .map(|f| f.included)
        .collect()
}

#[test]
fn wizard_steps_are_frames_method_processing() {
    assert_eq!(Step::ALL, [Step::Frames, Step::Method, Step::Processing]);
    let titles: Vec<&str> = Step::ALL.iter().map(Step::title).collect();
    assert_eq!(titles, ["Frames", "Method", "Processing"]);
    let mut w = analysed();
    assert_eq!(w.step(), Step::Frames);
    w.next().unwrap();
    assert_eq!(w.step(), Step::Method);
    w.start().unwrap();
    assert_eq!(w.step(), Step::Processing);
}

#[test]
fn frames_step_runs_no_analysis() {
    let w = two_groups();
    assert_eq!(w.step(), Step::Frames);
    // Nothing is pending: no frame has a class or metrics, and Next is open
    // at once, before any event has arrived.
    for g in w.groups() {
        for f in &g.frames {
            assert_eq!((f.class, f.deciding.is_empty()), (None, true));
            assert_eq!(f.decode_error, None);
        }
    }
    assert_eq!(w.next_blocked(), None);
    let mut w = w;
    w.next().unwrap();
    assert_eq!(w.step(), Step::Method);
}

#[test]
fn frames_step_lists_all_frames_toggled_on() {
    let w = two_groups();
    let g = &w.groups()[0];
    assert_eq!(g.name, "Group 1");
    let items: Vec<ItemId> = g.frames.iter().map(|f| f.item).collect();
    assert_eq!(items, [ItemId(0), ItemId(1), ItemId(2), ItemId(3)]);
    assert_eq!(on(&w, 1), [true; 4]);
    assert_eq!(on(&w, 2), [true; 3]);
    // A toggle works at once, both ways.
    let mut w = w;
    w.toggle(GroupId(1), ItemId(1), false);
    assert_eq!(on(&w, 1), [true, false, true, true]);
    w.toggle(GroupId(1), ItemId(1), true);
    assert_eq!(on(&w, 1), [true; 4]);
}

/// Wizard AC 3: All on, All off and Invert act on one group's frames.
#[test]
fn set_group_frames_all_on_off_invert() {
    let mut w = two_groups();
    w.toggle(GroupId(1), ItemId(1), false);
    w.toggle(GroupId(1), ItemId(3), false);
    assert_eq!(on(&w, 1), [true, false, true, false]);

    w.set_group_frames(GroupId(1), FramesOp::Invert);
    assert_eq!(on(&w, 1), [false, true, false, true]);
    w.set_group_frames(GroupId(1), FramesOp::AllOff);
    assert_eq!(on(&w, 1), [false, false, false, false]);
    assert_eq!(
        w.next_blocked().as_deref(),
        Some("Group 1 needs at least 2 frames")
    );
    w.set_group_frames(GroupId(1), FramesOp::AllOn);
    assert_eq!(on(&w, 1), [true, true, true, true]);

    // Another group is untouched, and so is an unknown one.
    assert_eq!(on(&w, 2), [true, true, true]);
    w.set_group_frames(GroupId(2), FramesOp::AllOff);
    w.set_group_frames(GroupId(9), FramesOp::Invert);
    assert_eq!(on(&w, 1), [true, true, true, true]);
    assert_eq!(on(&w, 2), [false, false, false]);

    // Quick actions touch decodable frames only: frame 1 of Group 1 carries a decoder message.
    let mut event = classified(1, &[Included; 4]);
    if let BatchEvent::Classified { analysis, .. } = &mut event {
        analysis.frames[1].decode_error = Some("bad header".to_owned());
    }
    w.apply_batch(event);
    w.toggle(GroupId(1), ItemId(1), false);
    w.set_group_frames(GroupId(1), FramesOp::AllOn);
    assert_eq!(
        on(&w, 1),
        [true, false, true, true],
        "All on skips the undecodable frame"
    );
    w.set_group_frames(GroupId(1), FramesOp::Invert);
    assert_eq!(
        on(&w, 1),
        [false, false, false, false],
        "Invert skips it too"
    );
    w.set_group_frames(GroupId(1), FramesOp::AllOn);
    w.set_group_frames(GroupId(1), FramesOp::AllOff);
    assert_eq!(on(&w, 1), [false, false, false, false]);
    w.set_group_frames(GroupId(1), FramesOp::AllOn);

    // The Method step has no frame switches.
    w.set_group_frames(GroupId(2), FramesOp::AllOn);
    w.next().unwrap();
    w.set_group_frames(GroupId(2), FramesOp::AllOff);
    assert_eq!(on(&w, 2), [true, true, true]);
}

#[test]
fn next_blocked_below_two_frames_with_message() {
    let mut w = analysed();
    assert_eq!(w.next_blocked(), None);
    // Group 2 down to one frame.
    w.toggle(GroupId(2), ItemId(4), false);
    assert_eq!(w.next_blocked(), None, "two frames still on");
    w.toggle(GroupId(2), ItemId(5), false);
    assert_eq!(
        w.next_blocked().as_deref(),
        Some("Group 2 needs at least 2 frames")
    );
    assert_eq!(
        w.next(),
        Err(WizardError::Blocked(
            "Group 2 needs at least 2 frames".to_owned()
        ))
    );
    assert_eq!(w.step(), Step::Frames);
    // Restoring a frame unblocks.
    w.toggle(GroupId(2), ItemId(5), true);
    assert_eq!(w.next_blocked(), None);
    assert!(w.next().is_ok());
}

#[test]
fn method_step_exposes_modes_methods_and_default_params() {
    assert_eq!(
        Wizard::TRANSFORM_MODES,
        [
            TransformMode::Auto,
            TransformMode::Reposition,
            TransformMode::ScaleTranslation,
            TransformMode::Similarity,
            TransformMode::Perspective,
        ]
    );
    assert_eq!(
        Wizard::METHODS,
        [MethodChoice::DepthMap, MethodChoice::Pyramid]
    );
    let mut w = analysed();
    w.next().unwrap();
    let s = w.settings();
    assert_eq!(s.transform, TransformMode::Auto);
    assert_eq!(s.method, MethodChoice::DepthMap);
    assert_eq!(s.depth_map.smoothing_radius, 16);
    assert_eq!(s.depth_map.transition_width, 1.0);
    assert_eq!(s.pyramid.levels, 6);
    assert_eq!(s.pyramid.activity_window, 3);
    assert_eq!(*s, StackSettings::default());
}

#[test]
fn back_keeps_toggles_and_choices() {
    let mut w = analysed();
    w.toggle(GroupId(1), ItemId(0), false);
    w.toggle(GroupId(1), ItemId(2), true);
    w.next().unwrap();
    let mut s = *w.settings();
    s.transform = TransformMode::Perspective;
    s.method = MethodChoice::Pyramid;
    s.pyramid.levels = 4;
    w.set_settings(s);
    w.back().unwrap();
    assert_eq!(w.step(), Step::Frames);
    assert_eq!(on(&w, 1), [false, true, true, true]);
    w.next().unwrap();
    assert_eq!(*w.settings(), s);
    // Back exists only from Method.
    w.back().unwrap();
    assert_eq!(w.back(), Err(WizardError::WrongStep(Step::Frames)));
}

#[test]
fn start_plans_exactly_toggled_on_frames() {
    let mut w = analysed();
    w.toggle(GroupId(1), ItemId(0), false);
    w.toggle(GroupId(1), ItemId(2), true);
    // Start exists only on Method.
    assert_eq!(w.start(), Err(WizardError::WrongStep(Step::Frames)));
    w.next().unwrap();
    let plan = w.start().unwrap();
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].group, GroupId(1));
    assert_eq!(plan[0].name, "Group 1");
    assert_eq!(plan[0].items, [ItemId(1), ItemId(2), ItemId(3)]);
    assert_eq!(plan[1].group, GroupId(2));
    assert_eq!(plan[1].items, [ItemId(4), ItemId(5), ItemId(6)]);
    // Every group starts queued.
    let batch = w.batch().unwrap();
    assert!(
        batch
            .groups
            .iter()
            .all(|g| g.state == GroupRunState::Queued && g.progress == 0.0)
    );
    // Toggles are frozen once processing runs.
    w.toggle(GroupId(1), ItemId(1), false);
    assert_eq!(on(&w, 1), [false, true, true, true]);
}

#[test]
fn close_is_allowed_only_before_processing_or_after_the_batch() {
    let mut w = analysed();
    assert!(w.can_close(), "Frames");
    w.next().unwrap();
    assert!(w.can_close(), "Method");
    w.start().unwrap();
    assert!(!w.can_close(), "batch queued");
    w.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Fusing,
    });
    w.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("a.tif"),
        },
    });
    assert!(!w.can_close(), "group 2 still queued");
    w.apply_batch(BatchEvent::State {
        group: GroupId(2),
        state: GroupRunState::Aligning,
    });
    assert!(!w.can_close(), "group 2 running");
}

#[test]
fn processing_end_exposes_final_states_outliers_and_close() {
    let mut w = analysed();
    w.next().unwrap();
    w.start().unwrap();
    // While the group runs nothing is reported as an outlier.
    assert!(w.outliers(GroupId(1)).is_empty());
    w.apply_batch(BatchEvent::Progress {
        group: GroupId(1),
        progress: 0.4,
    });
    assert_eq!(w.batch().unwrap().groups[0].progress, 0.4);
    w.apply_batch(classified(1, &[Included, Suspect, Excluded, Included]));
    w.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("stacked/a_stack.tif"),
        },
    });
    assert!(!w.can_close(), "group 2 still queued");
    w.apply_batch(BatchEvent::State {
        group: GroupId(2),
        state: GroupRunState::Failed {
            reason: "disk full".to_owned(),
        },
    });
    assert!(w.can_close());
    let groups = &w.batch().unwrap().groups;
    assert_eq!(
        groups[0].state,
        GroupRunState::Done {
            output: PathBuf::from("stacked/a_stack.tif")
        }
    );
    assert_eq!(groups[0].progress, 1.0);
    assert_eq!(
        groups[1].state,
        GroupRunState::Failed {
            reason: "disk full".to_owned()
        }
    );
    assert!(w.batch().unwrap().finished());
    // The done group lists its excluded and suspect frames with the metrics.
    let outliers = w.outliers(GroupId(1));
    let items: Vec<ItemId> = outliers.iter().map(|f| f.item).collect();
    assert_eq!(items, [ItemId(1), ItemId(2)]);
    assert_eq!(outliers[0].class, Some(Suspect));
    assert_eq!(outliers[0].deciding, vec![metric(0.95, Level::Suspect)]);
    assert_eq!(outliers[1].class, Some(Excluded));
    assert_eq!(outliers[1].deciding, vec![metric(0.5, Level::Exclude)]);
    // A failed group has none.
    assert!(w.outliers(GroupId(2)).is_empty());
}

#[test]
fn reincluding_an_excluded_frame_changes_the_refuse_plan() {
    let mut w = analysed();
    w.toggle(GroupId(1), ItemId(0), false);
    w.next().unwrap();
    w.start().unwrap();
    // Planned frames of group 1: items 1, 2, 3.
    w.apply_batch(classified(1, &[Included, Excluded, Included]));
    assert_eq!(w.refuse_indices(GroupId(1)), None, "not done yet");
    w.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("a.tif"),
        },
    });
    assert_eq!(
        w.planned_items(GroupId(1)),
        [ItemId(1), ItemId(2), ItemId(3)]
    );
    assert_eq!(w.refuse_indices(GroupId(1)), Some(vec![0, 2]));
    // Only an excluded frame can be re-included.
    assert!(!w.set_reinclude(GroupId(1), ItemId(1), true));
    assert!(w.set_reinclude(GroupId(1), ItemId(2), true));
    assert_eq!(w.refuse_indices(GroupId(1)), Some(vec![0, 1, 2]));
    assert!(w.set_reinclude(GroupId(1), ItemId(2), false));
    assert_eq!(w.refuse_indices(GroupId(1)), Some(vec![0, 2]));
}
