//! The wizard state machine, driven with fabricated analysis and batch events
//! (WIZ-01, OUT-01). No pixels are involved.

use stacker_core::align::model::TransformMode;
use stacker_core::jobs::Progress;
use stacker_core::library::{GroupId, ItemId};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::outlier::{
    AnalysisEvent, FrameAnalysis, GroupAnalysis, Level, Metric, MetricValue,
};
use stacker_core::stack::batch::{BatchEvent, GroupRunState};
use stacker_core::stack::settings::{MethodChoice, StackSettings};
use stacker_core::wizard::{AnalysisState, Step, Wizard, WizardError, WizardGroupInput};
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

fn analysis(classes: &[FrameClass]) -> AnalysisEvent {
    AnalysisEvent::Done(GroupAnalysis {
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
    })
}

use FrameClass::{Excluded, Included, Suspect};

/// Both groups analysed: group 1 has one excluded frame, group 2 is clean.
fn analysed() -> Wizard {
    let mut w = two_groups();
    w.apply_analysis(
        GroupId(1),
        analysis(&[Included, Suspect, Excluded, Included]),
    );
    w.apply_analysis(GroupId(2), analysis(&[Included, Included, Included]));
    w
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
fn analysis_progress_is_tracked_per_group() {
    let mut w = two_groups();
    assert!(
        w.groups()
            .iter()
            .all(|g| g.analysis == AnalysisState::Pending)
    );
    w.apply_analysis(GroupId(1), AnalysisEvent::Progress(Progress::new(1, 4)));
    w.apply_analysis(GroupId(2), AnalysisEvent::Progress(Progress::new(2, 3)));
    assert_eq!(w.groups()[0].analysis, AnalysisState::Running(0.25));
    assert_eq!(w.groups()[1].analysis, AnalysisState::Running(2.0 / 3.0));
    w.apply_analysis(GroupId(1), AnalysisEvent::Progress(Progress::new(3, 4)));
    assert_eq!(w.groups()[0].analysis, AnalysisState::Running(0.75));
    assert_eq!(w.groups()[1].analysis, AnalysisState::Running(2.0 / 3.0));
    w.apply_analysis(GroupId(1), analysis(&[Included; 4]));
    assert_eq!(w.groups()[0].analysis, AnalysisState::Done);
    assert_eq!(w.groups()[1].analysis, AnalysisState::Running(2.0 / 3.0));
    // Next waits for every group.
    assert!(w.next().is_err());
    assert_eq!(w.step(), Step::Frames);
}

#[test]
fn analysed_group_lists_frames_with_class_metrics_and_preset_toggle() {
    let w = analysed();
    let g = &w.groups()[0];
    assert_eq!(g.name, "Group 1");
    let items: Vec<ItemId> = g.frames.iter().map(|f| f.item).collect();
    assert_eq!(items, [ItemId(0), ItemId(1), ItemId(2), ItemId(3)]);
    let classes: Vec<_> = g.frames.iter().map(|f| f.class).collect();
    assert_eq!(
        classes,
        [
            Some(Included),
            Some(Suspect),
            Some(Excluded),
            Some(Included)
        ]
    );
    assert_eq!(g.frames[1].deciding, vec![metric(0.95, Level::Suspect)]);
    assert_eq!(g.frames[2].deciding, vec![metric(0.5, Level::Exclude)]);
    assert!(g.frames[0].deciding.is_empty());
    assert_eq!(on(&w, 1), [true, true, false, true]);
}

#[test]
fn excluded_frames_are_preset_off_others_on() {
    let mut w = two_groups();
    w.apply_analysis(GroupId(2), analysis(&[Excluded, Suspect, Included]));
    assert_eq!(on(&w, 2), [false, true, true]);
    // An undecodable frame arrives excluded with the decoder's message.
    let mut a = GroupAnalysis {
        frames: vec![],
        links: vec![],
    };
    for (class, error) in [(Included, None), (Excluded, Some("bad data".to_owned()))] {
        a.frames.push(FrameAnalysis {
            class,
            deciding: vec![],
            decode_error: error,
        });
    }
    let mut w = Wizard::open(vec![input(1, "Group 1", &[0, 1])]);
    w.apply_analysis(GroupId(1), AnalysisEvent::Done(a));
    assert_eq!(on(&w, 1), [true, false]);
    assert_eq!(
        w.groups()[0].frames[1].decode_error.as_deref(),
        Some("bad data")
    );
    // A toggle can overrule the preset, both ways.
    w.toggle(GroupId(1), ItemId(1), true);
    w.toggle(GroupId(1), ItemId(0), false);
    assert_eq!(on(&w, 1), [false, true]);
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
        Some("Group Group 2 needs at least 2 frames")
    );
    assert_eq!(
        w.next(),
        Err(WizardError::Blocked(
            "Group Group 2 needs at least 2 frames".to_owned()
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
fn processing_end_exposes_final_states_and_close() {
    let mut w = analysed();
    w.next().unwrap();
    w.start().unwrap();
    w.apply_batch(BatchEvent::Progress {
        group: GroupId(1),
        progress: 0.4,
    });
    assert_eq!(w.batch().unwrap().groups[0].progress, 0.4);
    w.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("stacked/a_stack.tif"),
        },
    });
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
}
