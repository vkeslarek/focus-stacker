//! The wizard presenters (Wizard AC 1-10, 14-17), read through `Stacker`.

use super::tests::FacadeFixtures;
use super::*;
use crate::outlier::classify::FrameClass;
use crate::outlier::{FrameAnalysis, GroupAnalysis, Level, Metric, MetricValue};
use crate::stack::batch::{BatchEvent, GroupRunState};
use crate::stack::settings::{MethodChoice, MethodChoice as Fusion, StackSettings};
use std::path::Path;

/// The helpers of the wizard tests: open wizards, started batches, posted events and the view of each step.
struct WizardFixtures;

impl WizardFixtures {
    /// Group 1 holds frames 0-3 and Group 2 frames 4-5, both checked, wizard open.
    fn open_wizard(directory: &Path) -> Stacker {
        FacadeFixtures::bracket(directory, 6);
        let mut stacker = Stacker::new(Arc::new(|| {}));
        stacker
            .execute(Command::OpenFolder(directory.to_path_buf()))
            .unwrap();
        for (first, last) in [(0, 3), (4, 5)] {
            for (item, mode) in [(first, SelectMode::Single), (last, SelectMode::Range)] {
                stacker
                    .execute(Command::SelectItem {
                        item: ItemId(item),
                        mode,
                    })
                    .unwrap();
            }
            stacker.execute(Command::NewGroupFromSelection).unwrap();
        }
        for group in 1..=2 {
            stacker
                .execute(Command::SetGroupChecked {
                    group: GroupId(group),
                    checked: true,
                })
                .unwrap();
        }
        stacker.session.open_wizard().unwrap();
        stacker
    }

    /// Switches one frame of a group on or off in the open wizard.
    fn toggle(stacker: &mut Stacker, group: u32, item: u32, on: bool) {
        stacker
            .session
            .wizard_mutable()
            .unwrap()
            .toggle(GroupId(group), ItemId(item), on);
    }

    /// The wizard view and its Frames step body.
    fn frames_view(stacker: &Stacker) -> (WizardView, FramesView) {
        let view = stacker.wizard().expect("the wizard is open");
        let WizardBody::Frames(frames) = view.body.clone() else {
            panic!("the Frames step shows");
        };
        (view, frames)
    }

    /// The wizard view and its Method step body.
    fn method_view(stacker: &Stacker) -> (WizardView, MethodView) {
        let view = stacker.wizard().expect("the wizard is open");
        let WizardBody::Method(method) = view.body.clone() else {
            panic!("the Method step shows");
        };
        (view, method)
    }

    /// Moves the open wizard from the Frames step to the Method step.
    fn to_method(stacker: &mut Stacker) {
        stacker.session.wizard_mutable().unwrap().advance().unwrap();
    }

    /// The key and the modified flag of every parameter of the Method step.
    fn modified_flags(method: &MethodView) -> Vec<(ParameterKey, bool)> {
        method
            .parameters
            .iter()
            .map(|parameter| match parameter {
                ParameterView::Slider { key, modified, .. }
                | ParameterView::Segmented { key, modified, .. } => (*key, *modified),
            })
            .collect()
    }

    /// Three four-frame groups, wizard on Processing. The worker's events stay
    /// unread: the tests post the run states themselves.
    fn started_batch(directory: &Path) -> Stacker {
        FacadeFixtures::bracket(directory, 12);
        let mut stacker = Stacker::new(Arc::new(|| {}));
        stacker.home = None;
        stacker
            .execute(Command::OpenFolder(directory.to_path_buf()))
            .unwrap();
        for first in [0, 4, 8] {
            for (item, mode) in [(first, SelectMode::Single), (first + 3, SelectMode::Range)] {
                stacker
                    .execute(Command::SelectItem {
                        item: ItemId(item),
                        mode,
                    })
                    .unwrap();
            }
            stacker.execute(Command::NewGroupFromSelection).unwrap();
        }
        for group in 1..=3 {
            stacker
                .execute(Command::SetGroupChecked {
                    group: GroupId(group),
                    checked: true,
                })
                .unwrap();
        }
        stacker.session.open_wizard().unwrap();
        Self::to_method(&mut stacker);
        stacker.session.start_processing().unwrap();
        stacker
    }

    /// Applies a batch event to the wizard, as `pump` does for a worker event.
    fn post(stacker: &mut Stacker, event: BatchEvent) {
        stacker.session.wizard_mutable().unwrap().apply_batch(event);
    }

    /// The event that sets the run state of group `group`.
    fn state(group: u32, state: GroupRunState) -> BatchEvent {
        BatchEvent::State {
            group: GroupId(group),
            state,
        }
    }

    /// The event that sets the progress of group `group`.
    fn progress(group: u32, progress: f32) -> BatchEvent {
        BatchEvent::Progress {
            group: GroupId(group),
            progress,
        }
    }

    /// The Done state of group `group`, with its output in the `stacked` folder of `directory`.
    fn done(directory: &Path, group: u32) -> GroupRunState {
        GroupRunState::Done {
            output: directory
                .join("stacked")
                .join(format!("f{}_stack.tif", (group - 1) * 4)),
        }
    }

    /// A metric value with its level.
    fn metric(metric: Metric, value: f32, level: Level) -> MetricValue {
        MetricValue {
            metric,
            value,
            level,
        }
    }

    /// Four frames: #1 excluded (scene match), #3 suspect (a moved region).
    fn flagged_analysis(group: u32) -> BatchEvent {
        let frame = |class, deciding| FrameAnalysis {
            class,
            deciding,
            decode_error: None,
        };
        BatchEvent::Classified {
            group: GroupId(group),
            analysis: GroupAnalysis {
                frames: vec![
                    frame(
                        FrameClass::Excluded,
                        vec![Self::metric(Metric::Zncc, 0.41, Level::Exclude)],
                    ),
                    frame(FrameClass::Included, vec![]),
                    frame(
                        FrameClass::Suspect,
                        vec![Self::metric(
                            Metric::TileCoherentCluster,
                            0.072,
                            Level::Suspect,
                        )],
                    ),
                    frame(FrameClass::Included, vec![]),
                ],
                links: vec![],
            },
        }
    }

    /// The wizard view and its Processing step body.
    fn processing_view(stacker: &Stacker) -> (WizardView, ProcessingView) {
        let view = stacker.wizard().expect("the wizard is open");
        let WizardBody::Processing(processing) = view.body.clone() else {
            panic!("the Processing step shows");
        };
        (view, processing)
    }

    /// The label and state of each phase of a run row.
    fn phase_states(row: &RunRowView) -> Vec<(&str, PhaseState)> {
        row.phases
            .iter()
            .map(|phase| (phase.label.as_str(), phase.state))
            .collect()
    }
}

/// The Frames step shows the stepper, the intro, a panel per group and a card per frame (Wizard AC 1, 2).
#[test]
fn api_frames_step_cards_and_copy() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_frames");
    let stacker = WizardFixtures::open_wizard(&directory);
    let (view, frames) = WizardFixtures::frames_view(&stacker);

    // Wizard AC 1: header, subtitle and stepper.
    assert_eq!(view.title, "Focus stacking");
    assert_eq!(view.subtitle, "2 groups · 6 frames · 16-bit TIFF");
    assert_eq!(view.step, WizardStep::Frames);
    assert!(!view.minimized);
    let steps: Vec<_> = view
        .steps
        .iter()
        .map(|step| (step.number, step.label.as_str(), step.state))
        .collect();
    assert_eq!(
        steps,
        [
            (1, "Frames", StepState::Current),
            (2, "Method", StepState::Upcoming),
            (3, "Processing", StepState::Upcoming),
        ]
    );
    let HeaderAction::Close(close) = &view.header_action else {
        panic!("Close shows before processing");
    };
    assert_eq!((close.label.as_str(), close.enabled), ("Close", true));

    // Wizard AC 2: the intro and one panel per group, every frame on.
    assert_eq!(
        frames.introduction,
        "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment."
    );
    let titles: Vec<_> = frames
        .groups
        .iter()
        .map(|group| (group.title.as_str(), group.summary.as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            ("Group 1", "4 frames · 4 on"),
            ("Group 2", "2 frames · 2 on")
        ]
    );
    let first = &frames.groups[0];
    let actions: Vec<_> = first
        .quick_actions
        .iter()
        .map(|action| (action.label.as_str(), action.enabled))
        .collect();
    assert_eq!(
        actions,
        [("All on", true), ("All off", true), ("Invert", true)]
    );
    assert_eq!(first.error, None);
    let cards: Vec<_> = first
        .frames
        .iter()
        .map(|card| {
            (
                card.index_label.as_str(),
                card.name.as_str(),
                card.on,
                card.enabled,
            )
        })
        .collect();
    assert_eq!(
        cards,
        [
            ("#01", "f0.png", true, true),
            ("#02", "f1.png", true, true),
            ("#03", "f2.png", true, true),
            ("#04", "f3.png", true, true),
        ]
    );
    assert!(first.frames.iter().all(|card| card.broken.is_none()));
    assert_eq!(first.frames[1].accessible_label, "#02 f1.png, on");
}

/// A frame the check could not decode shows "Can't decode" and a disabled switch.
#[test]
fn api_frames_step_flags_a_frame_that_cannot_be_decoded() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_frames_broken");
    let mut stacker = WizardFixtures::open_wizard(&directory);

    // A frame that cannot be decoded: "Can't decode" and a disabled switch.
    let broken = BatchEvent::Classified {
        group: GroupId(2),
        analysis: GroupAnalysis {
            frames: vec![
                FrameAnalysis {
                    class: FrameClass::Included,
                    deciding: vec![],
                    decode_error: None,
                },
                FrameAnalysis {
                    class: FrameClass::Excluded,
                    deciding: vec![],
                    decode_error: Some("bad header".to_owned()),
                },
            ],
            links: vec![],
        },
    };
    stacker
        .session
        .wizard_mutable()
        .unwrap()
        .apply_batch(broken);
    let (_, frames) = WizardFixtures::frames_view(&stacker);
    let card = &frames.groups[1].frames[1];
    assert_eq!(card.broken.as_deref(), Some("Can't decode"));
    assert!(!card.enabled);
    assert_eq!(card.accessible_label, "#02 f5.png, Can't decode");
    assert!(frames.groups[1].frames[0].enabled);
}

/// The Frames footer counts the frames that will be stacked, enables Next, and follows a frame
/// switched off (Wizard AC 6).
#[test]
fn api_frames_footer_count_and_next_enabled() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_footer");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    let (view, _) = WizardFixtures::frames_view(&stacker);
    let message = view.footer.message.expect("the footer counts the frames");
    assert_eq!(message.text, "6 frames will be stacked.");
    assert_eq!(message.kind, MessageKind::Information);
    assert_eq!(view.footer.buttons.len(), 1);
    let next = &view.footer.buttons[0];
    assert_eq!(
        (
            next.action,
            next.label.as_str(),
            next.enabled,
            next.emphasis
        ),
        (FooterAction::Next, "Next", true, Emphasis::Primary)
    );

    // Wizard AC 6: switching a frame off updates the group and the footer.
    WizardFixtures::toggle(&mut stacker, 1, 2, false);
    let (view, frames) = WizardFixtures::frames_view(&stacker);
    assert_eq!(frames.groups[0].summary, "4 frames · 3 on");
    assert!(!frames.groups[0].frames[2].on);
    assert_eq!(
        view.footer.message.unwrap().text,
        "5 frames will be stacked."
    );
    assert!(view.footer.buttons[0].enabled);
}

/// A group with fewer than two frames on shows its error in the panel and the footer and disables
/// Next (Wizard AC 5).
#[test]
fn api_group_below_two_frames_blocks_next() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_error");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::toggle(&mut stacker, 2, 4, false);
    let (view, frames) = WizardFixtures::frames_view(&stacker);

    // Wizard AC 5: the panel's header and the footer name the group.
    assert_eq!(frames.groups[0].error, None);
    assert_eq!(
        frames.groups[1].error.as_deref(),
        Some("Group 2 needs at least 2 frames")
    );
    let message = view.footer.message.unwrap();
    assert_eq!(message.text, "Group 2 needs at least 2 frames");
    assert_eq!(
        (message.tone, message.kind),
        (Tone::Danger, MessageKind::Error)
    );
    assert!(!view.footer.buttons[0].enabled, "Next is disabled");
    assert!(stacker.session.wizard_mutable().unwrap().advance().is_err());
}

/// The Method step shows the stepper, the intro, a disabled Reset and the five alignment options,
/// with Auto as the default and the selection (Wizard AC 7-9).
#[test]
fn api_method_step_stepper_reset_and_alignment_options() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_method_alignment");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let (view, method) = WizardFixtures::method_view(&stacker);

    let states: Vec<_> = view.steps.iter().map(|step| step.state).collect();
    assert_eq!(
        states,
        [StepState::Done, StepState::Current, StepState::Upcoming]
    );
    assert_eq!(
        method.introduction,
        "These settings apply to all 2 groups in this batch."
    );
    assert_eq!(
        (method.reset.label.as_str(), method.reset.enabled),
        ("Reset to defaults", false)
    );

    // Alignment: five rows, "Default" on Auto only, Auto selected.
    assert_eq!(method.alignment.title, "Alignment");
    assert_eq!(
        method.alignment.description,
        "How frames are lined up before fusing. Refocusing makes each frame slightly larger or smaller, so some correction is almost always needed."
    );
    let rows: Vec<_> = method
        .alignment
        .options
        .iter()
        .map(|option| {
            (
                option.label.as_str(),
                option.default_label.as_deref(),
                option.selected,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Auto", Some("Default"), true),
            ("Reposition", None, false),
            ("Scale + translation", None, false),
            ("Similarity", None, false),
            ("Perspective", None, false),
        ]
    );
    assert_eq!(
        method.alignment.options[0].description,
        "Starts with the simplest model and steps up only when frames don’t line up."
    );
    assert_eq!(
        method.alignment.options[4].description,
        "Full perspective correction for tilted setups. Slowest, and can bend the edges."
    );
    let keys: Vec<_> = method
        .alignment
        .options
        .iter()
        .map(|option| option.key)
        .collect();
    assert_eq!(
        keys,
        [
            TransformChoice::Auto,
            TransformChoice::Reposition,
            TransformChoice::ScaleTranslation,
            TransformChoice::Similarity,
            TransformChoice::Perspective
        ]
    );
}

/// The Method step shows the two fusion cards, with Depth map as the default and the selection
/// (Wizard AC 7-9).
#[test]
fn api_method_step_fusion_options() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_method_fusion");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let (_, method) = WizardFixtures::method_view(&stacker);

    // Fusion: two cards, Depth map is the default and selected.
    assert_eq!(method.fusion.title, "Fusion");
    assert_eq!(
        method.fusion.description,
        "How the sharp parts of each frame are combined into one image."
    );
    let cards: Vec<_> = method
        .fusion
        .options
        .iter()
        .map(|option| {
            (
                option.label.as_str(),
                option.default_label.as_deref(),
                option.selected,
            )
        })
        .collect();
    assert_eq!(
        cards,
        [
            ("Depth map", Some("Default"), true),
            ("Pyramid", None, false)
        ]
    );
    assert_eq!(
        method.fusion.options[1].description,
        "Blends detail from all frames at several scales. Keeps hairs and bristles, may add halos."
    );
}

/// The depth map sliders carry the core's ranges and defaults (AD-013), and the footer offers the
/// output note, Back and Start stacking (Wizard AC 7).
#[test]
fn api_method_step_sliders_and_footer() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_method_sliders");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let (view, method) = WizardFixtures::method_view(&stacker);

    // Depth map parameters with the core's ranges and defaults (AD-013).
    assert_eq!(method.parameters.len(), 2);
    let ParameterView::Slider {
        key,
        label,
        value,
        minimum,
        maximum,
        step,
        value_text,
        minimum_text,
        maximum_text,
        modified,
        ..
    } = &method.parameters[0]
    else {
        panic!("a slider");
    };
    assert_eq!(*key, ParameterKey::SmoothingRadius);
    assert_eq!(label, "Smoothing radius");
    assert_eq!((*value, *minimum, *maximum, *step), (16.0, 2.0, 64.0, 1.0));
    assert_eq!(
        (
            value_text.as_str(),
            minimum_text.as_str(),
            maximum_text.as_str()
        ),
        ("16 px", "2 px", "64 px")
    );
    assert!(!modified);
    let ParameterView::Slider {
        key,
        label,
        value,
        minimum,
        maximum,
        step,
        value_text,
        minimum_text,
        maximum_text,
        ..
    } = &method.parameters[1]
    else {
        panic!("a slider");
    };
    assert_eq!(*key, ParameterKey::TransitionWidth);
    assert_eq!(label, "Transition width");
    assert_eq!((*value, *minimum, *maximum), (1.0, 1.0, 4.0));
    assert!((*step - 0.1).abs() < 1e-9);
    assert_eq!(
        (
            value_text.as_str(),
            minimum_text.as_str(),
            maximum_text.as_str()
        ),
        ("1.0 frame", "1.0 frame", "4.0 frames")
    );

    // Wizard AC 7 footer: the output note, Back and Start stacking.
    assert_eq!(
        view.footer.message.unwrap().text,
        "Output: one 16-bit TIFF per group, saved in the stacked folder."
    );
    let buttons: Vec<_> = view
        .footer
        .buttons
        .iter()
        .map(|button| {
            (
                button.action,
                button.label.as_str(),
                button.enabled,
                button.emphasis,
            )
        })
        .collect();
    assert_eq!(
        buttons,
        [
            (FooterAction::Back, "Back", true, Emphasis::Normal),
            (
                FooterAction::Start,
                "Start stacking",
                true,
                Emphasis::Primary
            ),
        ]
    );
}

/// Choosing the pyramid method replaces the depth map sliders by Levels and the Activity window,
/// with the core's ranges.
#[test]
fn api_pyramid_parameters_replace_depth_parameters() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_pyramid");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let wizard = stacker.session.wizard_mutable().unwrap();
    wizard.set_settings(StackSettings {
        method: MethodChoice::Pyramid,
        ..StackSettings::default()
    });
    let (_, method) = WizardFixtures::method_view(&stacker);

    let selected: Vec<_> = method
        .fusion
        .options
        .iter()
        .map(|option| option.selected)
        .collect();
    assert_eq!(selected, [false, true]);
    assert_eq!(
        method.parameters.len(),
        2,
        "Levels and Activity window only"
    );
    let ParameterView::Slider {
        key,
        label,
        value,
        minimum,
        maximum,
        value_text,
        minimum_text,
        maximum_text,
        ..
    } = &method.parameters[0]
    else {
        panic!("the Levels slider");
    };
    assert_eq!(*key, ParameterKey::PyramidLevels);
    assert_eq!(label, "Levels");
    assert_eq!((*value, *minimum, *maximum), (6.0, 3.0, 8.0));
    assert_eq!(
        (
            value_text.as_str(),
            minimum_text.as_str(),
            maximum_text.as_str()
        ),
        ("6 levels", "3 levels", "8 levels")
    );
    let ParameterView::Segmented {
        key,
        label,
        options,
        help,
        ..
    } = &method.parameters[1]
    else {
        panic!("the Activity window control");
    };
    assert_eq!(*key, ParameterKey::ActivityWindow);
    assert_eq!(label, "Activity window");
    let segments: Vec<_> = options
        .iter()
        .map(|option| (option.label.as_str(), option.value, option.selected))
        .collect();
    assert_eq!(
        segments,
        [
            ("3 × 3", 3.0, true),
            ("5 × 5", 5.0, false),
            ("7 × 7", 7.0, false)
        ]
    );
    assert_eq!(
        help,
        "The area used to judge which frame is sharpest at each point. Larger is steadier on noisy frames; smaller keeps the finest texture."
    );
}

/// Only a changed parameter gets the dot (Wizard AC 9), and a changed parameter, method or
/// transform enables Reset.
#[test]
fn api_modified_parameter_dot_and_reset_enabled() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_modified");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let (_, method) = WizardFixtures::method_view(&stacker);
    assert!(
        WizardFixtures::modified_flags(&method)
            .iter()
            .all(|(_, modified)| !modified)
    );
    assert!(!method.reset.enabled, "every setting is at its default");

    // Wizard AC 9: only the changed parameter gets the dot.
    let mut settings = StackSettings::default();
    settings.depth_map.smoothing_radius = 20;
    stacker
        .session
        .wizard_mutable()
        .unwrap()
        .set_settings(settings);
    let (_, method) = WizardFixtures::method_view(&stacker);
    assert_eq!(
        WizardFixtures::modified_flags(&method),
        [
            (ParameterKey::SmoothingRadius, true),
            (ParameterKey::TransitionWidth, false)
        ]
    );
    assert!(method.reset.enabled);

    // A pyramid parameter, and a transform change alone, enable Reset too.
    let mut settings = StackSettings {
        method: MethodChoice::Pyramid,
        ..StackSettings::default()
    };
    settings.pyramid.activity_window = 5;
    stacker
        .session
        .wizard_mutable()
        .unwrap()
        .set_settings(settings);
    let (_, method) = WizardFixtures::method_view(&stacker);
    assert_eq!(
        WizardFixtures::modified_flags(&method),
        [
            (ParameterKey::PyramidLevels, false),
            (ParameterKey::ActivityWindow, true)
        ]
    );
    assert!(method.reset.enabled);

    let settings = StackSettings {
        transform: crate::align::model::TransformMode::Similarity,
        ..StackSettings::default()
    };
    stacker
        .session
        .wizard_mutable()
        .unwrap()
        .set_settings(settings);
    let (_, method) = WizardFixtures::method_view(&stacker);
    assert!(
        WizardFixtures::modified_flags(&method)
            .iter()
            .all(|(_, modified)| !modified)
    );
    assert!(method.reset.enabled, "a non-default alignment is a change");
}

/// `ResetParameters` puts the transform, the method and every parameter back to their defaults, so the
/// Method step reads as it opened (Wizard AC 10).
#[test]
fn api_reset_restores_defaults() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_reset");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let (_, fresh) = WizardFixtures::method_view(&stacker);

    // Change the transform, the method and every parameter through the commands.
    let defaults = StackSettings::default();
    for command in [
        Command::SetTransform(TransformChoice::Perspective),
        Command::SetFusion(FusionChoice::Pyramid),
        Command::SetParameter {
            key: ParameterKey::SmoothingRadius,
            value: 30.0,
        },
        Command::SetParameter {
            key: ParameterKey::TransitionWidth,
            value: 2.5,
        },
        Command::SetParameter {
            key: ParameterKey::PyramidLevels,
            value: 4.0,
        },
        Command::SetParameter {
            key: ParameterKey::ActivityWindow,
            value: 7.0,
        },
    ] {
        stacker.execute(command).unwrap();
    }
    let changed_settings = *stacker.session.wizard().unwrap().settings();
    assert_ne!(changed_settings.transform, defaults.transform);
    assert_ne!(changed_settings.method, defaults.method);
    assert_ne!(
        changed_settings.depth_map.smoothing_radius,
        defaults.depth_map.smoothing_radius
    );
    assert_ne!(
        changed_settings.depth_map.transition_width,
        defaults.depth_map.transition_width
    );
    assert_ne!(changed_settings.pyramid.levels, defaults.pyramid.levels);
    assert_ne!(
        changed_settings.pyramid.activity_window,
        defaults.pyramid.activity_window
    );
    let (_, changed) = WizardFixtures::method_view(&stacker);
    assert_ne!(changed, fresh);
    assert!(changed.reset.enabled);

    // Reset (Wizard AC 10) is the command: the defaults of transform, method
    // and every parameter, so the Method step reads as it opened.
    assert_eq!(stacker.execute(Command::ResetParameters), Ok(Outcome::Done));
    let reset_settings = *stacker.session.wizard().unwrap().settings();
    assert_eq!(reset_settings.transform, defaults.transform);
    assert_eq!(reset_settings.method, defaults.method);
    assert_eq!(reset_settings.depth_map, defaults.depth_map);
    assert_eq!(reset_settings.pyramid, defaults.pyramid);
    let (_, reset) = WizardFixtures::method_view(&stacker);
    assert_eq!(reset, fresh);
    assert!(!reset.reset.enabled);
}

/// The sentences of the Method step are the spec's, character for character, and a single group
/// reads singular (Wizard AC 7, 13).
#[test]
fn api_wizard_copy_matches_the_written_text() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_copy");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let (_, method) = WizardFixtures::method_view(&stacker);

    // Wizard AC 7 and 13: the sentences the spec writes, character for character.
    let labels: Vec<_> = method
        .alignment
        .options
        .iter()
        .map(|option| option.description.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Starts with the simplest model and steps up only when frames don’t line up.",
            "Shift only. For a rail or stage that moves without any focus breathing.",
            "Shift and zoom. Corrects focus breathing on a still subject; the usual pick for macro.",
            "Adds rotation. For handheld sequences or a stage that twists slightly.",
            "Full perspective correction for tilted setups. Slowest, and can bend the edges.",
        ]
    );
    assert_eq!(
        method.fusion.options[0].description,
        "Takes each pixel from its sharpest frame. Clean, natural colour; best for solid subjects."
    );
    let ParameterView::Slider { help, .. } = &method.parameters[0] else {
        panic!("a slider");
    };
    assert_eq!(
        help,
        "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges."
    );
    let ParameterView::Slider { help, .. } = &method.parameters[1] else {
        panic!("a slider");
    };
    assert_eq!(
        help,
        "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp."
    );

    // One group reads singular.
    let mut one =
        WizardFixtures::open_wizard(&FacadeFixtures::temporary_directory("api_wiz_copy_one"));
    one.session.close_wizard().unwrap();
    one.execute(Command::SetGroupChecked {
        group: GroupId(2),
        checked: false,
    })
    .unwrap();
    one.session.open_wizard().unwrap();
    WizardFixtures::to_method(&mut one);
    let (view, method) = WizardFixtures::method_view(&one);
    assert_eq!(view.subtitle, "1 group · 4 frames · 16-bit TIFF");
    assert_eq!(
        method.introduction,
        "These settings apply to the group in this batch."
    );
}

/// While the batch runs, the Processing step shows the summary, the footer and a row per group (Wizard AC 11).
#[test]
fn api_processing_running_summary_and_rows() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_running");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, GroupRunState::Checking),
    );
    WizardFixtures::post(
        &mut stacker,
        BatchEvent::Checked {
            group: GroupId(2),
            progress: crate::jobs::Progress::new(14, 31),
        },
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(2, 0.45));
    let (view, processing) = WizardFixtures::processing_view(&stacker);

    // Wizard AC 11: heading, summary, folder, bar, the header and the footer.
    assert_eq!(processing.heading, "Stacking 3 groups");
    assert_eq!(processing.summary, "1 of 3 done · Group 2 checking frames");
    assert_eq!(
        processing.output_directory,
        directory.join("stacked").display().to_string()
    );
    assert_eq!(processing.tone, Tone::Accent);
    assert!((processing.fraction - (1.0 + 0.45) / 3.0).abs() < 1e-5);
    assert_eq!(view.step, WizardStep::Processing);
    let HeaderAction::Minimize(minimize) = &view.header_action else {
        panic!("Minimize shows while the batch runs");
    };
    assert_eq!(minimize.label, "Minimize to progress bar");
    let states: Vec<_> = view.steps.iter().map(|step| step.state).collect();
    assert_eq!(
        states,
        [StepState::Done, StepState::Done, StepState::Current]
    );
    let message = view.footer.message.unwrap();
    assert_eq!(
        message.text,
        "Groups in the batch stay locked in the main window until they finish."
    );
    let buttons: Vec<_> = view
        .footer
        .buttons
        .iter()
        .map(|button| (button.action, button.label.as_str(), button.emphasis))
        .collect();
    assert_eq!(
        buttons,
        [
            (FooterAction::Minimize, "Minimize", Emphasis::Normal),
            (FooterAction::Cancel, "Cancel", Emphasis::Destructive),
        ]
    );
}

/// Each row of a running batch shows its title, thumbnail, chip, phases and dimming (Wizard AC 11).
#[test]
fn api_processing_rows_show_chip_phases_and_dimmed_state() {
    use PhaseState::{Current, Done, Pending};
    let directory = FacadeFixtures::temporary_directory("api_wiz_running_rows");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, GroupRunState::Checking),
    );
    WizardFixtures::post(
        &mut stacker,
        BatchEvent::Checked {
            group: GroupId(2),
            progress: crate::jobs::Progress::new(14, 31),
        },
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(2, 0.45));
    let (_, processing) = WizardFixtures::processing_view(&stacker);

    // One row per group, with the thumbnail of a middle frame.
    let titles: Vec<_> = processing
        .rows
        .iter()
        .map(|row| row.title.as_str())
        .collect();
    assert_eq!(titles, ["Group 1", "Group 2", "Group 3"]);
    assert_eq!(processing.rows[1].frames_text, "4 frames in");
    assert_eq!(processing.rows[1].thumbnail, Some(ItemId(6)));
    let chips: Vec<_> = processing
        .rows
        .iter()
        .map(|row| (row.chip.label.as_str(), row.chip.tone))
        .collect();
    assert_eq!(
        chips,
        [
            ("Done", Tone::Success),
            ("Checking frames", Tone::Accent),
            ("Queued", Tone::Muted)
        ]
    );
    assert_eq!(
        WizardFixtures::phase_states(&processing.rows[0]),
        [("Align", Done), ("Check frames", Done), ("Fuse", Done)]
    );
    assert_eq!(
        WizardFixtures::phase_states(&processing.rows[1]),
        [
            ("Align", Done),
            ("Check frames", Current),
            ("Fuse", Pending)
        ]
    );
    assert_eq!(
        WizardFixtures::phase_states(&processing.rows[2]),
        [
            ("Align", Pending),
            ("Check frames", Pending),
            ("Fuse", Pending)
        ]
    );
    assert!(!processing.rows[0].dimmed && !processing.rows[1].dimmed && processing.rows[2].dimmed);
}

/// A queued row waits for the start or for the previous group, an aligning row shows its frame
/// count and a checking row shows the pair count the core reports.
#[test]
fn api_run_row_details_waiting_aligning_and_checking() {
    use PhaseState::{Current, Pending};
    let directory = FacadeFixtures::temporary_directory("api_wiz_details_working");
    let mut stacker = WizardFixtures::started_batch(&directory);
    let row0 = |stacker: &Stacker| WizardFixtures::processing_view(stacker).1.rows[0].clone();
    let progress_of = |row: &RunRowView| match &row.detail {
        RunDetail::Progress(bar) => (bar.label.clone(), bar.value_text.clone(), bar.fraction),
        other => panic!("a bar, got {other:?}"),
    };

    // Queued: the first group waits for nothing but the start, the next for
    // the one before it.
    let (_, processing) = WizardFixtures::processing_view(&stacker);
    assert_eq!(
        processing.rows[0].detail,
        RunDetail::Text {
            text: "Waiting to start".into(),
            tone: Tone::Muted
        }
    );
    assert_eq!(
        processing.rows[1].detail,
        RunDetail::Text {
            text: "Waiting for Group 1".into(),
            tone: Tone::Muted
        }
    );

    // Aligning: "<done> / <total>" frames from the alignment's share.
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, GroupRunState::Aligning),
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(1, 0.3));
    let row = row0(&stacker);
    assert_eq!(row.chip.label, "Aligning");
    assert_eq!(
        WizardFixtures::phase_states(&row),
        [
            ("Align", Current),
            ("Check frames", Pending),
            ("Fuse", Pending)
        ]
    );
    let (label, value, fraction) = progress_of(&row);
    assert_eq!(
        (label.as_str(), value.as_str()),
        ("Aligning frames", "2 / 4")
    );
    assert!((fraction - 0.5).abs() < 1e-5);

    // Checking: the pair count the core reports.
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, GroupRunState::Checking),
    );
    WizardFixtures::post(
        &mut stacker,
        BatchEvent::Checked {
            group: GroupId(1),
            progress: crate::jobs::Progress::new(1, 3),
        },
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(1, 0.43));
    let (label, value, _) = progress_of(&row0(&stacker));
    assert_eq!(
        (label.as_str(), value.as_str()),
        ("Checking frames for outliers", "1 / 3")
    );
}

/// A fusing row shows the method, the percentage and the frame check summary, and lists no frames
/// left out before the group is done.
#[test]
fn api_run_row_details_fusing() {
    use PhaseState::{Current, Done};
    let directory = FacadeFixtures::temporary_directory("api_wiz_details_fusing");
    let mut stacker = WizardFixtures::started_batch(&directory);
    let row0 = |stacker: &Stacker| WizardFixtures::processing_view(stacker).1.rows[0].clone();
    let progress_of = |row: &RunRowView| match &row.detail {
        RunDetail::Progress(bar) => (bar.label.clone(), bar.value_text.clone(), bar.fraction),
        other => panic!("a bar, got {other:?}"),
    };

    // Fusing: the method, the percentage and the frame check summary.
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, GroupRunState::Fusing),
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(1, 0.75));
    let row = row0(&stacker);
    assert_eq!(row.chip.label, "Fusing");
    assert_eq!(
        WizardFixtures::phase_states(&row),
        [("Align", Done), ("Check frames", Done), ("Fuse", Current)]
    );
    let (label, value, fraction) = progress_of(&row);
    assert_eq!(
        (label.as_str(), value.as_str()),
        ("Fusing with the depth map", "50%")
    );
    assert!((fraction - 0.5).abs() < 1e-5);
    assert_eq!(
        row.check_summary,
        Some(CheckSummaryView {
            label: Some("Frame check:".into()),
            excluded_text: "1 excluded".into(),
            suspect_text: "1 suspect".into()
        })
    );
    assert!(
        row.left_out.is_none(),
        "nothing is listed before the group is done"
    );
    assert_eq!(row.frames_text, "4 frames in");
    let mut settings = *stacker.session.wizard().unwrap().settings();
    settings.method = Fusion::Pyramid;
    stacker
        .session
        .wizard_mutable()
        .unwrap()
        .set_settings(settings);
    assert_eq!(progress_of(&row0(&stacker)).0, "Fusing with the pyramid");
}

/// A done row shows its output path (AD-011) and Show in folder; a failed row shows its reason and
/// crosses the phase it stopped in.
#[test]
fn api_run_row_details_done_and_failed() {
    use PhaseState::{Failed, Pending};
    let directory = FacadeFixtures::temporary_directory("api_wiz_details_final");
    let mut stacker = WizardFixtures::started_batch(&directory);
    let row0 = |stacker: &Stacker| WizardFixtures::processing_view(stacker).1.rows[0].clone();

    // Done: the output as the folder shows it (AD-011), and "Show in folder".
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    let row = row0(&stacker);
    assert_eq!(
        row.detail,
        RunDetail::Output {
            path_text: "stacked/f0_stack.tif".into()
        }
    );
    assert_eq!(
        row.reveal.as_ref().map(|action| action.label.as_str()),
        Some("Show in folder")
    );

    // Failed: the reason, the phase the group stopped in crossed.
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(
            2,
            GroupRunState::Failed {
                reason: "Could not be aligned".into(),
            },
        ),
    );
    let (_, processing) = WizardFixtures::processing_view(&stacker);
    assert_eq!(
        processing.rows[1].detail,
        RunDetail::Failure {
            reason: "Could not be aligned".into()
        }
    );
    assert_eq!(
        WizardFixtures::phase_states(&processing.rows[1]),
        [
            ("Align", Failed),
            ("Check frames", Pending),
            ("Fuse", Pending)
        ]
    );
    assert_eq!(
        processing.rows[1].chip,
        ChipView {
            label: "Failed".into(),
            tone: Tone::Danger
        }
    );
    assert!(processing.rows[1].dimmed && processing.rows[1].reveal.is_none());
}

/// A cancelled batch reads Batch cancelled with its counts, and its cancelled rows read Cancelled
/// (Wizard AC 14).
#[test]
fn api_cancelled_batch_summary() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_cancelled");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, GroupRunState::Cancelled),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(3, GroupRunState::Cancelled),
    );
    let (view, processing) = WizardFixtures::processing_view(&stacker);

    // Wizard AC 14.
    assert_eq!(processing.heading, "Batch cancelled");
    assert_eq!(processing.summary, "1 stacked · 2 cancelled");
    assert_eq!(processing.tone, Tone::Muted);
    assert!((processing.fraction - 1.0 / 3.0).abs() < 1e-5);
    for row in &processing.rows[1..] {
        assert_eq!(
            row.detail,
            RunDetail::Text {
                text: "Cancelled. Nothing was written.".into(),
                tone: Tone::Muted
            }
        );
        assert_eq!(row.chip.label, "Cancelled");
        assert!(row.dimmed);
    }
    assert!(matches!(view.header_action, HeaderAction::Close(_)));
    assert_eq!(view.footer.message, None);
    let labels: Vec<_> = view
        .footer
        .buttons
        .iter()
        .map(|button| button.label.as_str())
        .collect();
    assert_eq!(labels, ["Open output folder", "Close"]);
}

/// A finished batch with a failed group reads Batch finished with its counts, checks every step and
/// offers Open output folder and Close (Wizard AC 15).
#[test]
fn api_finished_batch_with_failure() {
    use PhaseState::{Done, Failed, Pending};
    let directory = FacadeFixtures::temporary_directory("api_wiz_finished");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, WizardFixtures::done(&directory, 2)),
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(3, 0.1));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(
            3,
            GroupRunState::Failed {
                reason: "Could not be aligned: frame #04 overlaps frame #03 by less than 60%."
                    .into(),
            },
        ),
    );
    let (view, processing) = WizardFixtures::processing_view(&stacker);

    // Wizard AC 15.
    assert_eq!(processing.heading, "Batch finished");
    assert_eq!(processing.summary, "2 stacked · 1 failed");
    assert_eq!((processing.tone, processing.fraction), (Tone::Success, 1.0));
    let states: Vec<_> = view.steps.iter().map(|step| step.state).collect();
    assert_eq!(states, [StepState::Done; 3], "every step is checked");
    assert!(matches!(view.header_action, HeaderAction::Close(_)));
    assert_eq!(view.footer.message, None);
    let buttons: Vec<_> = view
        .footer
        .buttons
        .iter()
        .map(|button| (button.action, button.label.as_str(), button.emphasis))
        .collect();
    assert_eq!(
        buttons,
        [
            (
                FooterAction::OpenOutputFolder,
                "Open output folder",
                Emphasis::Normal
            ),
            (FooterAction::Close, "Close", Emphasis::Primary),
        ]
    );
    // A done group: "<k> of <m> fused" (the excluded frame is out), chip, path.
    assert_eq!(processing.rows[0].frames_text, "3 of 4 fused");
    assert_eq!(processing.rows[1].frames_text, "4 of 4 fused");
    assert_eq!(processing.rows[0].chip.label, "Done");
    assert_eq!(
        processing.rows[0].detail,
        RunDetail::Output {
            path_text: "stacked/f0_stack.tif".into()
        }
    );
    // The failed group: Align crossed, reason in the row.
    assert_eq!(processing.rows[2].chip.label, "Failed");
    assert_eq!(
        WizardFixtures::phase_states(&processing.rows[2]),
        [
            ("Align", Failed),
            ("Check frames", Pending),
            ("Fuse", Pending)
        ]
    );
    assert_eq!(
        processing.rows[2].detail,
        RunDetail::Failure {
            reason: "Could not be aligned: frame #04 overlaps frame #03 by less than 60%.".into()
        }
    );
    assert_eq!(
        WizardFixtures::phase_states(&processing.rows[0]),
        [("Align", Done), ("Check frames", Done), ("Fuse", Done)]
    );
}

/// The first done group that left frames out opens by itself and lists an excluded frame, which can
/// be switched, and a suspect frame, which stays used, with their reasons and metrics (Wizard AC
/// 16, AD-010).
#[test]
fn api_left_out_rows_list_the_excluded_and_suspect_frames() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_left_out");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(2));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, WizardFixtures::done(&directory, 2)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(3, WizardFixtures::done(&directory, 3)),
    );
    let left = |stacker: &Stacker, row: usize| {
        WizardFixtures::processing_view(stacker).1.rows[row]
            .left_out
            .clone()
    };

    let panel = left(&stacker, 0).expect("Group 1 left frames out");
    // Wizard AC 16: the first done group opens by itself, the next stays closed.
    assert_eq!(panel.label, "Frames left out");
    assert!(panel.expanded);
    assert!(!left(&stacker, 1).unwrap().expanded);
    assert_eq!(panel.summary.label, None);
    assert_eq!(panel.summary.excluded_text, "1 excluded");
    assert_eq!(panel.summary.suspect_text, "1 suspect");
    assert_eq!(panel.rows.len(), 2);

    let excluded = &panel.rows[0];
    assert_eq!(excluded.item, ItemId(0));
    assert_eq!(
        (excluded.name.as_str(), excluded.index_label.as_str()),
        ("f0.png", "Frame #01")
    );
    assert_eq!(
        excluded.badge,
        ChipView {
            label: "Excluded".into(),
            tone: Tone::Danger
        }
    );
    assert_eq!(excluded.reason, "Does not match the scene");
    assert_eq!(excluded.warning, None);
    assert_eq!(excluded.metrics_text, "scene match 0.41");
    assert_eq!(excluded.toggle_label, "Left out");
    assert!(!excluded.used && !excluded.changed && excluded.enabled);

    // A suspect frame: used, its switch on and disabled (AD-010).
    let suspect = &panel.rows[1];
    assert_eq!(suspect.item, ItemId(2));
    assert_eq!(suspect.index_label, "Frame #03");
    assert_eq!(
        suspect.badge,
        ChipView {
            label: "Suspect".into(),
            tone: Tone::Warning
        }
    );
    assert_eq!(suspect.reason, "Subject moved in part of the frame");
    assert_eq!(
        suspect.warning.as_deref(),
        Some("Used in the fusion. Check this area in the result.")
    );
    assert_eq!(suspect.metrics_text, "moved region 7.2% of area");
    assert_eq!(suspect.toggle_label, "Used");
    assert!(suspect.used && !suspect.changed && !suspect.enabled);

    // Nothing differs yet: the note as it opens, the button disabled.
    assert_eq!(
        panel.note,
        "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites f0_stack.tif."
    );
    assert_eq!(
        (panel.refuse.label.as_str(), panel.refuse.enabled),
        ("Re-fuse group", false)
    );
}

/// Putting an excluded frame back is a change that enables Re-fuse, a flipped disclosure inverts
/// how the group opens, and a done group with nothing flagged shows the frame check instead (Wizard
/// AC 16).
#[test]
fn api_left_out_rows_reinclude_toggle_and_frame_check() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_left_out_changes");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(2));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, WizardFixtures::done(&directory, 1)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, WizardFixtures::done(&directory, 2)),
    );
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(3, WizardFixtures::done(&directory, 3)),
    );
    let left = |stacker: &Stacker, row: usize| {
        WizardFixtures::processing_view(stacker).1.rows[row]
            .left_out
            .clone()
    };

    // Putting the excluded frame back is a change; the suspect one cannot move.
    stacker
        .session
        .reinclude(GroupId(1), &[ItemId(0), ItemId(2)])
        .unwrap();
    let (_, processing) = WizardFixtures::processing_view(&stacker);
    let panel = processing.rows[0].left_out.clone().unwrap();
    assert_eq!(processing.rows[0].frames_text, "4 of 4 fused");
    assert!(panel.rows[0].used && panel.rows[0].changed && panel.rows[0].enabled);
    assert_eq!(panel.rows[0].toggle_label, "Used");
    assert!(panel.rows[1].used && !panel.rows[1].changed && !panel.rows[1].enabled);
    assert_eq!(
        panel.note,
        "Changes ready. Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites f0_stack.tif."
    );
    assert!(panel.refuse.enabled);

    // The disclosure the user flipped.
    stacker.shell.left_out_expanded.insert(GroupId(1));
    stacker.shell.left_out_expanded.insert(GroupId(2));
    assert!(!left(&stacker, 0).unwrap().expanded);
    assert!(left(&stacker, 1).unwrap().expanded);

    // A done group with nothing flagged shows the frame check instead.
    let (_, processing) = WizardFixtures::processing_view(&stacker);
    assert!(processing.rows[2].left_out.is_none());
    assert_eq!(
        processing.rows[2].check_summary,
        Some(CheckSummaryView {
            label: Some("Frame check:".into()),
            excluded_text: "0 excluded".into(),
            suspect_text: "0 suspect".into()
        })
    );
}

/// A group that fuses again shows Re-fusing, its reused alignment, disabled switches and the footer
/// notice (Wizard AC 17).
#[test]
fn api_refusing_row_and_footer() {
    use PhaseState::{Current, Done};
    let directory = FacadeFixtures::temporary_directory("api_wiz_refusing");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(1));
    for group in 1..=3 {
        WizardFixtures::post(
            &mut stacker,
            WizardFixtures::state(group, WizardFixtures::done(&directory, group)),
        );
    }
    stacker.session.reinclude(GroupId(1), &[ItemId(0)]).unwrap();
    stacker.shell.record_output(
        GroupId(1),
        directory.join("stacked").join("f0_stack.tif"),
        vec![],
    );

    // What `Session::refuse` posts: the group leaves Done and fuses again.
    stacker.shell.refusing.insert(GroupId(1));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(1, GroupRunState::Fusing),
    );
    WizardFixtures::post(&mut stacker, WizardFixtures::progress(1, 0.4));
    let (view, processing) = WizardFixtures::processing_view(&stacker);

    // Wizard AC 17.
    assert_eq!(processing.heading, "Batch finished");
    assert_eq!(
        processing.summary,
        "2 stacked · 0 failed · re-fusing Group 1"
    );
    let row = &processing.rows[0];
    assert_eq!(
        row.chip,
        ChipView {
            label: "Re-fusing".into(),
            tone: Tone::Accent
        }
    );
    assert_eq!(
        WizardFixtures::phase_states(row),
        [
            ("Align · reused", Done),
            ("Check frames", Done),
            ("Fuse", Current)
        ]
    );
    assert_eq!(
        row.detail,
        RunDetail::Progress(ProgressView {
            label: "Re-fusing with the saved alignment".into(),
            value_text: "40%".into(),
            fraction: 0.4
        })
    );
    assert_eq!(row.frames_text, "4 of 4 fused");
    assert!(row.reveal.is_none());
    let left_out = row.left_out.as_ref().expect("the frames stay listed");
    assert!(
        left_out.rows.iter().all(|row| !row.enabled),
        "the switches are disabled"
    );
    assert_eq!(
        left_out.note,
        "Re-fusing with the saved alignment. f0_stack.tif is replaced when it finishes; the other groups are untouched."
    );
    assert_eq!(
        (left_out.refuse.label.as_str(), left_out.refuse.enabled),
        ("Re-fusing…", false)
    );
    let message = view.footer.message.unwrap();
    assert_eq!(
        message.text,
        "Re-fusing Group 1. You can close; it keeps running in the main window."
    );
    assert_eq!(message.kind, MessageKind::Busy);
    let HeaderAction::Close(close) = &view.header_action else {
        panic!("Close shows while only a re-fuse runs");
    };
    assert!(close.enabled);
    let labels: Vec<_> = view
        .footer
        .buttons
        .iter()
        .map(|button| button.label.as_str())
        .collect();
    assert_eq!(labels, ["Open output folder", "Close"]);
    // The other rows are untouched.
    assert_eq!(processing.rows[1].chip.label, "Done");
}

/// While only a re-fuse runs, Close hides the wizard and the bar keeps showing it; once the re-fuse
/// ends, Close closes the wizard (Wizard AC 17).
#[test]
fn api_close_while_refusing_hides_the_wizard_and_keeps_the_bar() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_close_refusing");
    let mut stacker = WizardFixtures::started_batch(&directory);
    for group in 1..=3 {
        WizardFixtures::post(
            &mut stacker,
            WizardFixtures::state(group, WizardFixtures::done(&directory, group)),
        );
    }
    // Nothing runs: there is nothing to minimize.
    assert_eq!(
        stacker.execute(Command::MinimizeWizard),
        Err(ApiError::WrongStep)
    );
    assert_eq!(
        stacker.execute(Command::CancelBatch),
        Err(ApiError::WrongStep)
    );

    // A re-fuse runs (what `Session::refuse` posts): Close hides the wizard.
    stacker.shell.refusing.insert(GroupId(2));
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, GroupRunState::Fusing),
    );
    assert_eq!(stacker.execute(Command::CloseWizard), Ok(Outcome::Done));
    let view = stacker.wizard().expect("the wizard keeps existing");
    assert!(view.minimized);
    let bar = stacker.batch_bar().expect("the bar shows the re-fuse");
    assert!(bar.running);
    assert_eq!(bar.detail, "Group 2 · Fusing…");

    // The re-fuse ends: the group is done again and Close really closes.
    WizardFixtures::post(
        &mut stacker,
        WizardFixtures::state(2, WizardFixtures::done(&directory, 2)),
    );
    assert_eq!(stacker.execute(Command::RestoreWizard), Ok(Outcome::Done));
    assert!(!stacker.wizard().unwrap().minimized);
    assert!(stacker.shell.refusing.is_empty());
    assert_eq!(stacker.execute(Command::CloseWizard), Ok(Outcome::Done));
    assert_eq!(stacker.wizard(), None);
    assert_eq!(
        stacker.execute(Command::RestoreWizard),
        Err(ApiError::NoWizard)
    );
}

/// The first done group with frames left out opens by itself, `ToggleLeftOut` flips it, and an
/// unknown group is refused.
#[test]
fn api_first_done_group_with_left_out_frames_opens() {
    let directory = FacadeFixtures::temporary_directory("api_wiz_first_open");
    let mut stacker = WizardFixtures::started_batch(&directory);
    WizardFixtures::post(&mut stacker, WizardFixtures::flagged_analysis(2));
    for group in 1..=3 {
        WizardFixtures::post(
            &mut stacker,
            WizardFixtures::state(group, WizardFixtures::done(&directory, group)),
        );
    }
    let (_, processing) = WizardFixtures::processing_view(&stacker);
    assert!(
        processing.rows[0].left_out.is_none(),
        "Group 1 left nothing out"
    );
    assert!(processing.rows[1].left_out.as_ref().unwrap().expanded);

    // A flipped disclosure closes it, and flipping again opens it.
    stacker.execute(Command::ToggleLeftOut(GroupId(2))).unwrap();
    assert!(
        !WizardFixtures::processing_view(&stacker).1.rows[1]
            .left_out
            .as_ref()
            .unwrap()
            .expanded
    );
    stacker.execute(Command::ToggleLeftOut(GroupId(2))).unwrap();
    assert!(
        WizardFixtures::processing_view(&stacker).1.rows[1]
            .left_out
            .as_ref()
            .unwrap()
            .expanded
    );
    assert_eq!(
        stacker.execute(Command::ToggleLeftOut(GroupId(9))),
        Err(ApiError::UnknownGroup(GroupId(9)))
    );
}

/// Starting the batch unchecks and locks its groups and hides the Focus stacking action (U13).
#[test]
fn api_start_stacking_unchecks_the_batch_groups() {
    // UI design system U13: `Main.dc.html` `minWiz` clears the checks.
    let directory = FacadeFixtures::temporary_directory("api_start_unchecks");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    for section in stacker.browser().sections {
        if matches!(section.key, SectionKey::Group(_)) {
            assert!(section.check.as_ref().is_some_and(|check| check.checked));
        }
    }
    WizardFixtures::to_method(&mut stacker);
    assert_eq!(stacker.execute(Command::StartStacking), Ok(Outcome::Done));
    let view = stacker.browser();
    let groups: Vec<_> = view
        .sections
        .iter()
        .filter(|section| matches!(section.key, SectionKey::Group(_)))
        .collect();
    assert_eq!(groups.len(), 2);
    for section in groups {
        let check = section
            .check
            .as_ref()
            .expect("the group keeps its check box");
        assert!(!check.checked, "{} is still checked", section.title);
        assert!(!check.enabled, "{} is locked", section.title);
    }
    assert_eq!(view.toolbar.stack_action, None);
}
/// `SetParameter` refuses NaN and infinite values for every parameter and leaves the settings
/// unchanged.
#[test]
fn api_set_parameter_refuses_a_value_that_is_not_finite_and_changes_nothing() {
    let directory = FacadeFixtures::temporary_directory("api_param_nan");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    WizardFixtures::to_method(&mut stacker);
    let before = *stacker.session.wizard().unwrap().settings();
    for key in [
        ParameterKey::SmoothingRadius,
        ParameterKey::TransitionWidth,
        ParameterKey::PyramidLevels,
        ParameterKey::ActivityWindow,
    ] {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let Err(ApiError::Blocked(message)) =
                stacker.execute(Command::SetParameter { key, value })
            else {
                panic!("{key:?} {value} must be refused");
            };
            assert!(message.contains(&format!("{key:?}")), "{message}");
        }
    }
    assert_eq!(*stacker.session.wizard().unwrap().settings(), before);
}

/// A failed group crosses the phase its progress had reached: Align, Check frames or Fuse.
#[test]
fn api_failed_group_crosses_the_phase_of_its_progress() {
    use PhaseState::{Done, Failed, Pending};
    // Progress inside Align, Check frames and Fuse: the crossed phase follows it.
    for (progress_at, want) in [
        (0.1, [Failed, Pending, Pending]),
        (0.45, [Done, Failed, Pending]),
        (0.75, [Done, Done, Failed]),
    ] {
        let directory = FacadeFixtures::temporary_directory("api_wiz_failed_phase");
        let mut stacker = WizardFixtures::started_batch(&directory);
        WizardFixtures::post(&mut stacker, WizardFixtures::progress(1, progress_at));
        WizardFixtures::post(
            &mut stacker,
            WizardFixtures::state(
                1,
                GroupRunState::Failed {
                    reason: "Ran out of memory".into(),
                },
            ),
        );
        let (_, processing) = WizardFixtures::processing_view(&stacker);
        let got: Vec<PhaseState> = processing.rows[0]
            .phases
            .iter()
            .map(|phase| phase.state)
            .collect();
        assert_eq!(got, want, "failed at progress {progress_at}");
    }
}

/// A group that failed or was cancelled is checked again when its batch event arrives, so it can
/// run again; a stacked group stays unchecked.
#[test]
fn failed_and_cancelled_groups_are_checked_again_and_stacked_ones_are_not() {
    let directory = FacadeFixtures::temporary_directory("api_uncheck_stacked");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    // As after the start of a batch, which clears the checks (U13).
    stacker.execute(Command::UncheckAllGroups).unwrap();
    for (group, state) in [
        (
            1,
            GroupRunState::Done {
                output: directory.join("one.tif"),
            },
        ),
        (
            2,
            GroupRunState::Failed {
                reason: "no".into(),
            },
        ),
    ] {
        stacker
            .session
            .post_batch_event(WizardFixtures::state(group, state));
    }
    stacker.session.pump();
    assert_eq!(stacker.session.library().selected_groups(), [GroupId(2)]);
    stacker
        .session
        .post_batch_event(WizardFixtures::state(1, GroupRunState::Cancelled));
    stacker.session.pump();
    assert_eq!(
        stacker.session.library().selected_groups(),
        [GroupId(1), GroupId(2)]
    );
}

/// Uncheck all clears every checked group and hides the Focus stacking action.
#[test]
fn uncheck_all_groups_clears_every_check() {
    let directory = FacadeFixtures::temporary_directory("api_uncheck_all");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    assert_eq!(stacker.session.library().selected_groups().len(), 2);
    assert_eq!(
        stacker.execute(Command::UncheckAllGroups),
        Ok(Outcome::Done)
    );
    assert!(stacker.session.library().selected_groups().is_empty());
    assert_eq!(stacker.browser().toolbar.stack_action, None);
}

/// A re-fuse that fails or is cancelled leaves its done group unchecked, since the group and its
/// output exist already.
#[test]
fn a_failed_refuse_does_not_check_the_group_again() {
    let directory = FacadeFixtures::temporary_directory("api_refuse_unchecked");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    stacker.execute(Command::UncheckAllGroups).unwrap();
    stacker.session.mark_refusing(GroupId(1));
    for group in [1, 2] {
        stacker.session.post_batch_event(WizardFixtures::state(
            group,
            GroupRunState::Failed {
                reason: "no".into(),
            },
        ));
    }
    stacker.session.pump();
    assert_eq!(stacker.session.library().selected_groups(), [GroupId(2)]);
}

/// Uncheck all leaves a locked group as it is, the way `SetGroupChecked` refuses it.
#[test]
fn uncheck_all_groups_skips_locked_groups() {
    let directory = FacadeFixtures::temporary_directory("api_uncheck_locked");
    let mut stacker = WizardFixtures::open_wizard(&directory);
    stacker.session.lock_groups(&[GroupId(1)]);
    assert_eq!(
        stacker.execute(Command::UncheckAllGroups),
        Ok(Outcome::Done)
    );
    assert_eq!(stacker.session.library().selected_groups(), [GroupId(1)]);
}
