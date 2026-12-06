//! The wizard state machine, driven with fabricated batch events (WIZ-01,
//! OUT-01). No pixels are involved.

use stacker_core::align::model::TransformMode;
use stacker_core::api::view::FramesOperation;
use stacker_core::library::{GroupId, ItemId};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::outlier::{FrameAnalysis, GroupAnalysis, Level, Metric, MetricValue};
use stacker_core::stack::batch::{BatchEvent, GroupRunState};
use stacker_core::stack::settings::{MethodChoice, StackSettings};
use stacker_core::wizard::{Step, Wizard, WizardError, WizardGroupInput};
use std::path::PathBuf;

use FrameClass::{Excluded, Included, Suspect};

/// The wizard as the tests open it, and the events that drive it.
struct WizardFixture;

impl WizardFixture {
    /// The wizard input of group `id` called `name` with the items numbered `items`.
    fn input(id: u32, name: &str, items: &[u32]) -> WizardGroupInput {
        WizardGroupInput {
            id: GroupId(id),
            name: name.to_owned(),
            items: items.iter().map(|&number| ItemId(number)).collect(),
        }
    }

    /// The wizard over two groups as it opens: Group 1 with items 0 to 3, Group 2 with items 4 to
    /// 6, every frame on, nothing analysed.
    fn two_groups() -> Wizard {
        Wizard::open(vec![
            WizardFixture::input(1, "Group 1", &[0, 1, 2, 3]),
            WizardFixture::input(2, "Group 2", &[4, 5, 6]),
        ])
    }

    /// A ZNCC metric value with the given `value` and `level`.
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
                            FrameClass::Suspect => {
                                vec![WizardFixture::metric(0.95, Level::Suspect)]
                            }
                            FrameClass::Excluded => {
                                vec![WizardFixture::metric(0.5, Level::Exclude)]
                            }
                        },
                        decode_error: None,
                    })
                    .collect(),
                links: vec![],
            },
        }
    }

    /// Whether each frame of the group numbered `group_number` is switched on, in order.
    fn frames_on(wizard: &Wizard, group_number: u32) -> Vec<bool> {
        wizard
            .groups()
            .iter()
            .find(|group| group.id == GroupId(group_number))
            .unwrap()
            .frames
            .iter()
            .map(|frame| frame.included)
            .collect()
    }
}

/// The wizard has the steps Frames, Method and Processing in that order, and Next and Start move through them.
#[test]
fn wizard_steps_are_frames_method_processing() {
    assert_eq!(Step::ALL, [Step::Frames, Step::Method, Step::Processing]);
    let titles: Vec<&str> = Step::ALL.iter().map(Step::title).collect();
    assert_eq!(titles, ["Frames", "Method", "Processing"]);
    let mut wizard = WizardFixture::two_groups();
    assert_eq!(wizard.step(), Step::Frames);
    wizard.advance().unwrap();
    assert_eq!(wizard.step(), Step::Method);
    wizard.start().unwrap();
    assert_eq!(wizard.step(), Step::Processing);
}

/// The Frames step runs no analysis: no frame has a class, metrics or decode error, and Next is open at once.
#[test]
fn frames_step_runs_no_analysis() {
    let wizard = WizardFixture::two_groups();
    assert_eq!(wizard.step(), Step::Frames);
    // Nothing is pending: no frame has a class or metrics, and Next is open
    // at once, before any event has arrived.
    for group in wizard.groups() {
        for frame in &group.frames {
            assert_eq!((frame.class, frame.deciding.is_empty()), (None, true));
            assert_eq!(frame.decode_error, None);
        }
    }
    assert_eq!(wizard.next_blocked(), None);
    let mut wizard = wizard;
    wizard.advance().unwrap();
    assert_eq!(wizard.step(), Step::Method);
}

/// The Frames step lists every frame of each group switched on, and a toggle takes effect at once in both directions.
#[test]
fn frames_step_lists_all_frames_toggled_on() {
    let wizard = WizardFixture::two_groups();
    let group = &wizard.groups()[0];
    assert_eq!(group.name, "Group 1");
    let items: Vec<ItemId> = group.frames.iter().map(|frame| frame.item).collect();
    assert_eq!(items, [ItemId(0), ItemId(1), ItemId(2), ItemId(3)]);
    assert_eq!(WizardFixture::frames_on(&wizard, 1), [true; 4]);
    assert_eq!(WizardFixture::frames_on(&wizard, 2), [true; 3]);
    // A toggle works at once, both ways.
    let mut wizard = wizard;
    wizard.toggle(GroupId(1), ItemId(1), false);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [true, false, true, true]
    );
    wizard.toggle(GroupId(1), ItemId(1), true);
    assert_eq!(WizardFixture::frames_on(&wizard, 1), [true; 4]);
}

/// Wizard AC 3: All on, All off and Invert act on one group's frames.
#[test]
fn set_group_frames_all_on_off_invert() {
    let mut wizard = WizardFixture::two_groups();
    wizard.toggle(GroupId(1), ItemId(1), false);
    wizard.toggle(GroupId(1), ItemId(3), false);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [true, false, true, false]
    );

    wizard.set_group_frames(GroupId(1), FramesOperation::Invert);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [false, true, false, true]
    );
    wizard.set_group_frames(GroupId(1), FramesOperation::AllOff);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [false, false, false, false]
    );
    assert_eq!(
        wizard.next_blocked().as_deref(),
        Some("Group 1 needs at least 2 frames")
    );
    wizard.set_group_frames(GroupId(1), FramesOperation::AllOn);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [true, true, true, true]
    );

    // Another group is untouched, and so is an unknown one.
    assert_eq!(WizardFixture::frames_on(&wizard, 2), [true, true, true]);
    wizard.set_group_frames(GroupId(2), FramesOperation::AllOff);
    wizard.set_group_frames(GroupId(9), FramesOperation::Invert);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [true, true, true, true]
    );
    assert_eq!(WizardFixture::frames_on(&wizard, 2), [false, false, false]);

    // Quick actions touch decodable frames only: frame 1 of Group 1 carries a decoder message.
    let mut event = WizardFixture::classified(1, &[Included; 4]);
    if let BatchEvent::Classified { analysis, .. } = &mut event {
        analysis.frames[1].decode_error = Some("bad header".to_owned());
    }
    wizard.apply_batch(event);
    wizard.toggle(GroupId(1), ItemId(1), false);
    wizard.set_group_frames(GroupId(1), FramesOperation::AllOn);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [true, false, true, true],
        "All on skips the undecodable frame"
    );
    wizard.set_group_frames(GroupId(1), FramesOperation::Invert);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [false, false, false, false],
        "Invert skips it too"
    );
    wizard.set_group_frames(GroupId(1), FramesOperation::AllOn);
    wizard.set_group_frames(GroupId(1), FramesOperation::AllOff);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [false, false, false, false]
    );
    wizard.set_group_frames(GroupId(1), FramesOperation::AllOn);

    // The Method step has no frame switches.
    wizard.set_group_frames(GroupId(2), FramesOperation::AllOn);
    wizard.advance().unwrap();
    wizard.set_group_frames(GroupId(2), FramesOperation::AllOff);
    assert_eq!(WizardFixture::frames_on(&wizard, 2), [true, true, true]);
}

/// Next is blocked with a message naming the group while a group has fewer than two frames on, and opens again when a frame is switched back on.
#[test]
fn next_blocked_below_two_frames_with_message() {
    let mut wizard = WizardFixture::two_groups();
    assert_eq!(wizard.next_blocked(), None);
    // Group 2 down to one frame.
    wizard.toggle(GroupId(2), ItemId(4), false);
    assert_eq!(wizard.next_blocked(), None, "two frames still on");
    wizard.toggle(GroupId(2), ItemId(5), false);
    assert_eq!(
        wizard.next_blocked().as_deref(),
        Some("Group 2 needs at least 2 frames")
    );
    assert_eq!(
        wizard.advance(),
        Err(WizardError::Blocked(
            "Group 2 needs at least 2 frames".to_owned()
        ))
    );
    assert_eq!(wizard.step(), Step::Frames);
    // Restoring a frame unblocks.
    wizard.toggle(GroupId(2), ItemId(5), true);
    assert_eq!(wizard.next_blocked(), None);
    assert!(wizard.advance().is_ok());
}

/// The Method step offers the five alignment modes and the two fusion methods, with the default settings.
#[test]
fn method_step_exposes_modes_methods_and_default_parameters() {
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
    let mut wizard = WizardFixture::two_groups();
    wizard.advance().unwrap();
    let settings = wizard.settings();
    assert_eq!(settings.transform, TransformMode::Auto);
    assert_eq!(settings.method, MethodChoice::DepthMap);
    assert_eq!(settings.depth_map.smoothing_radius, 16);
    assert_eq!(settings.depth_map.transition_width, 1.0);
    assert_eq!(settings.pyramid.levels, 6);
    assert_eq!(settings.pyramid.activity_window, 3);
    assert_eq!(*settings, StackSettings::default());
}

/// Back from Method keeps the frame toggles and the settings chosen, and exists only from Method.
#[test]
fn back_keeps_toggles_and_choices() {
    let mut wizard = WizardFixture::two_groups();
    wizard.toggle(GroupId(1), ItemId(0), false);
    wizard.toggle(GroupId(1), ItemId(2), true);
    wizard.advance().unwrap();
    let mut settings = *wizard.settings();
    settings.transform = TransformMode::Perspective;
    settings.method = MethodChoice::Pyramid;
    settings.pyramid.levels = 4;
    wizard.set_settings(settings);
    wizard.back().unwrap();
    assert_eq!(wizard.step(), Step::Frames);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [false, true, true, true]
    );
    wizard.advance().unwrap();
    assert_eq!(*wizard.settings(), settings);
    // Back exists only from Method.
    wizard.back().unwrap();
    assert_eq!(wizard.back(), Err(WizardError::WrongStep(Step::Frames)));
}

/// Start plans exactly the frames switched on, starts every group queued with no progress, and freezes the toggles; it exists only on Method.
#[test]
fn start_plans_exactly_toggled_on_frames() {
    let mut wizard = WizardFixture::two_groups();
    wizard.toggle(GroupId(1), ItemId(0), false);
    wizard.toggle(GroupId(1), ItemId(2), true);
    // Start exists only on Method.
    assert_eq!(wizard.start(), Err(WizardError::WrongStep(Step::Frames)));
    wizard.advance().unwrap();
    let plan = wizard.start().unwrap();
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].group, GroupId(1));
    assert_eq!(plan[0].name, "Group 1");
    assert_eq!(plan[0].items, [ItemId(1), ItemId(2), ItemId(3)]);
    assert_eq!(plan[1].group, GroupId(2));
    assert_eq!(plan[1].items, [ItemId(4), ItemId(5), ItemId(6)]);
    // Every group starts queued.
    let batch = wizard.batch().unwrap();
    assert!(
        batch
            .groups
            .iter()
            .all(|group| group.state == GroupRunState::Queued && group.progress == 0.0)
    );
    // Toggles are frozen once processing runs.
    wizard.toggle(GroupId(1), ItemId(1), false);
    assert_eq!(
        WizardFixture::frames_on(&wizard, 1),
        [false, true, true, true]
    );
}

/// The wizard can close on Frames and Method, cannot while the batch runs, and can once every group is final.
#[test]
fn close_is_allowed_only_before_processing_or_after_the_batch() {
    let mut wizard = WizardFixture::two_groups();
    assert!(wizard.can_close(), "Frames");
    wizard.advance().unwrap();
    assert!(wizard.can_close(), "Method");
    wizard.start().unwrap();
    assert!(!wizard.can_close(), "batch queued");
    wizard.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Fusing,
    });
    wizard.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("a.tif"),
        },
    });
    assert!(!wizard.can_close(), "group 2 still queued");
    wizard.apply_batch(BatchEvent::State {
        group: GroupId(2),
        state: GroupRunState::Aligning,
    });
    assert!(!wizard.can_close(), "group 2 running");
}

/// At the end of processing the groups show their final states and progress, the done group lists its suspect and excluded frames with the deciding metrics, a failed group lists none, and the wizard can close.
#[test]
fn processing_end_exposes_final_states_outliers_and_close() {
    let mut wizard = WizardFixture::two_groups();
    wizard.advance().unwrap();
    wizard.start().unwrap();
    // While the group runs nothing is reported as an outlier.
    assert!(wizard.outliers(GroupId(1)).is_empty());
    wizard.apply_batch(BatchEvent::Progress {
        group: GroupId(1),
        progress: 0.4,
    });
    assert_eq!(wizard.batch().unwrap().groups[0].progress, 0.4);
    wizard.apply_batch(WizardFixture::classified(
        1,
        &[Included, Suspect, Excluded, Included],
    ));
    wizard.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("stacked/a_stack.tif"),
        },
    });
    assert!(!wizard.can_close(), "group 2 still queued");
    wizard.apply_batch(BatchEvent::State {
        group: GroupId(2),
        state: GroupRunState::Failed {
            reason: "disk full".to_owned(),
        },
    });
    assert!(wizard.can_close());
    let groups = &wizard.batch().unwrap().groups;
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
    assert!(wizard.batch().unwrap().finished());
    // The done group lists its excluded and suspect frames with the metrics.
    let outliers = wizard.outliers(GroupId(1));
    let items: Vec<ItemId> = outliers.iter().map(|frame| frame.item).collect();
    assert_eq!(items, [ItemId(1), ItemId(2)]);
    assert_eq!(outliers[0].class, Some(Suspect));
    assert_eq!(
        outliers[0].deciding,
        vec![WizardFixture::metric(0.95, Level::Suspect)]
    );
    assert_eq!(outliers[1].class, Some(Excluded));
    assert_eq!(
        outliers[1].deciding,
        vec![WizardFixture::metric(0.5, Level::Exclude)]
    );
    // A failed group has none.
    assert!(wizard.outliers(GroupId(2)).is_empty());
}

/// Re-including an excluded frame of a done group adds it to the frames that a re-fuse uses; a frame that is not excluded cannot be re-included.
#[test]
fn reincluding_an_excluded_frame_changes_the_refuse_plan() {
    let mut wizard = WizardFixture::two_groups();
    wizard.toggle(GroupId(1), ItemId(0), false);
    wizard.advance().unwrap();
    wizard.start().unwrap();
    // Planned frames of group 1: items 1, 2, 3.
    wizard.apply_batch(WizardFixture::classified(
        1,
        &[Included, Excluded, Included],
    ));
    assert_eq!(wizard.refuse_indices(GroupId(1)), None, "not done yet");
    wizard.apply_batch(BatchEvent::State {
        group: GroupId(1),
        state: GroupRunState::Done {
            output: PathBuf::from("a.tif"),
        },
    });
    assert_eq!(
        wizard.planned_items(GroupId(1)),
        [ItemId(1), ItemId(2), ItemId(3)]
    );
    assert_eq!(wizard.refuse_indices(GroupId(1)), Some(vec![0, 2]));
    // Only an excluded frame can be re-included.
    assert!(!wizard.set_reinclude(GroupId(1), ItemId(1), true));
    assert!(wizard.set_reinclude(GroupId(1), ItemId(2), true));
    assert_eq!(wizard.refuse_indices(GroupId(1)), Some(vec![0, 1, 2]));
    assert!(wizard.set_reinclude(GroupId(1), ItemId(2), false));
    assert_eq!(wizard.refuse_indices(GroupId(1)), Some(vec![0, 2]));
}
