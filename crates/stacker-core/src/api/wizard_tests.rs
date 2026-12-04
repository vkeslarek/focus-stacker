//! The wizard presenters (Wizard AC 1-10, 14-17), read through `Stacker`.

use super::tests::{bracket, temp_dir};
use super::*;
use crate::outlier::classify::FrameClass;
use crate::outlier::{FrameAnalysis, GroupAnalysis};
use crate::stack::batch::BatchEvent;
use crate::stack::settings::{MethodChoice, StackSettings};
use std::path::Path;

/// Group 1 holds frames 0-3 and Group 2 frames 4-5, both checked, wizard open.
fn open_wizard(dir: &Path) -> Stacker {
    bracket(dir, 6);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker
        .execute(Command::OpenFolder(dir.to_path_buf()))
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
    for g in 1..=2 {
        stacker
            .execute(Command::SetGroupChecked {
                group: GroupId(g),
                checked: true,
            })
            .unwrap();
    }
    stacker.session.open_wizard().unwrap();
    stacker
}

fn toggle(stacker: &mut Stacker, group: u32, item: u32, on: bool) {
    stacker
        .session
        .wizard_mut()
        .unwrap()
        .toggle(GroupId(group), ItemId(item), on);
}

fn frames_view(stacker: &Stacker) -> (WizardView, FramesView) {
    let view = stacker.wizard().expect("the wizard is open");
    let WizardBody::Frames(frames) = view.body.clone() else {
        panic!("the Frames step shows");
    };
    (view, frames)
}

fn method_view(stacker: &Stacker) -> (WizardView, MethodView) {
    let view = stacker.wizard().expect("the wizard is open");
    let WizardBody::Method(method) = view.body.clone() else {
        panic!("the Method step shows");
    };
    (view, method)
}

fn to_method(stacker: &mut Stacker) {
    stacker.session.wizard_mut().unwrap().next().unwrap();
}

#[test]
fn api_frames_step_cards_and_copy() {
    let dir = temp_dir("api_wiz_frames");
    let mut stacker = open_wizard(&dir);
    let (view, frames) = frames_view(&stacker);

    // Wizard AC 1: header, subtitle and stepper.
    assert_eq!(view.title, "Focus stacking");
    assert_eq!(view.subtitle, "2 groups · 6 frames · 16-bit TIFF");
    assert_eq!(view.step, WizardStep::Frames);
    assert!(!view.minimized);
    let steps: Vec<_> = view
        .steps
        .iter()
        .map(|s| (s.number, s.label.as_str(), s.state))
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
        frames.intro,
        "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment."
    );
    let titles: Vec<_> = frames
        .groups
        .iter()
        .map(|g| (g.title.as_str(), g.summary.as_str()))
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
        .map(|a| (a.label.as_str(), a.enabled))
        .collect();
    assert_eq!(
        actions,
        [("All on", true), ("All off", true), ("Invert", true)]
    );
    assert_eq!(first.error, None);
    let cards: Vec<_> = first
        .frames
        .iter()
        .map(|c| (c.index_label.as_str(), c.name.as_str(), c.on, c.enabled))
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
    assert!(first.frames.iter().all(|c| c.broken.is_none()));
    assert_eq!(first.frames[1].accessible_label, "#02 f1.png, on");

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
    stacker.session.wizard_mut().unwrap().apply_batch(broken);
    let (_, frames) = frames_view(&stacker);
    let card = &frames.groups[1].frames[1];
    assert_eq!(card.broken.as_deref(), Some("Can't decode"));
    assert!(!card.enabled);
    assert_eq!(card.accessible_label, "#02 f5.png, Can't decode");
    assert!(frames.groups[1].frames[0].enabled);
}

#[test]
fn api_frames_footer_count_and_next_enabled() {
    let dir = temp_dir("api_wiz_footer");
    let mut stacker = open_wizard(&dir);
    let (view, _) = frames_view(&stacker);
    let message = view.footer.message.expect("the footer counts the frames");
    assert_eq!(message.text, "6 frames will be stacked.");
    assert_eq!(message.kind, MessageKind::Info);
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
    toggle(&mut stacker, 1, 2, false);
    let (view, frames) = frames_view(&stacker);
    assert_eq!(frames.groups[0].summary, "4 frames · 3 on");
    assert!(!frames.groups[0].frames[2].on);
    assert_eq!(
        view.footer.message.unwrap().text,
        "5 frames will be stacked."
    );
    assert!(view.footer.buttons[0].enabled);
}

#[test]
fn api_group_below_two_frames_blocks_next() {
    let dir = temp_dir("api_wiz_error");
    let mut stacker = open_wizard(&dir);
    toggle(&mut stacker, 2, 4, false);
    let (view, frames) = frames_view(&stacker);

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
    assert!(stacker.session.wizard_mut().unwrap().next().is_err());
}

#[test]
fn api_method_step_copy_and_options() {
    let dir = temp_dir("api_wiz_method");
    let mut stacker = open_wizard(&dir);
    to_method(&mut stacker);
    let (view, method) = method_view(&stacker);

    let states: Vec<_> = view.steps.iter().map(|s| s.state).collect();
    assert_eq!(
        states,
        [StepState::Done, StepState::Current, StepState::Upcoming]
    );
    assert_eq!(
        method.intro,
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
        .map(|o| (o.label.as_str(), o.default_label.as_deref(), o.selected))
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
    let keys: Vec<_> = method.alignment.options.iter().map(|o| o.key).collect();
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
        .map(|o| (o.label.as_str(), o.default_label.as_deref(), o.selected))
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

    // Depth map parameters with the core's ranges and defaults (AD-013).
    assert_eq!(method.params.len(), 2);
    let ParamView::Slider {
        key,
        label,
        value,
        min,
        max,
        step,
        value_text,
        min_text,
        max_text,
        modified,
        ..
    } = &method.params[0]
    else {
        panic!("a slider");
    };
    assert_eq!(*key, ParamKey::SmoothingRadius);
    assert_eq!(label, "Smoothing radius");
    assert_eq!((*value, *min, *max, *step), (16.0, 2.0, 64.0, 1.0));
    assert_eq!(
        (value_text.as_str(), min_text.as_str(), max_text.as_str()),
        ("16 px", "2 px", "64 px")
    );
    assert!(!modified);
    let ParamView::Slider {
        key,
        label,
        value,
        min,
        max,
        step,
        value_text,
        min_text,
        max_text,
        ..
    } = &method.params[1]
    else {
        panic!("a slider");
    };
    assert_eq!(*key, ParamKey::TransitionWidth);
    assert_eq!(label, "Transition width");
    assert_eq!((*value, *min, *max), (1.0, 1.0, 4.0));
    assert!((*step - 0.1).abs() < 1e-9);
    assert_eq!(
        (value_text.as_str(), min_text.as_str(), max_text.as_str()),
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
        .map(|b| (b.action, b.label.as_str(), b.enabled, b.emphasis))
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

#[test]
fn api_pyramid_params_replace_depth_params() {
    let dir = temp_dir("api_wiz_pyramid");
    let mut stacker = open_wizard(&dir);
    to_method(&mut stacker);
    let wizard = stacker.session.wizard_mut().unwrap();
    wizard.set_settings(StackSettings {
        method: MethodChoice::Pyramid,
        ..StackSettings::default()
    });
    let (_, method) = method_view(&stacker);

    let selected: Vec<_> = method.fusion.options.iter().map(|o| o.selected).collect();
    assert_eq!(selected, [false, true]);
    assert_eq!(method.params.len(), 2, "Levels and Activity window only");
    let ParamView::Slider {
        key,
        label,
        value,
        min,
        max,
        value_text,
        min_text,
        max_text,
        ..
    } = &method.params[0]
    else {
        panic!("the Levels slider");
    };
    assert_eq!(*key, ParamKey::PyramidLevels);
    assert_eq!(label, "Levels");
    assert_eq!((*value, *min, *max), (6.0, 3.0, 8.0));
    assert_eq!(
        (value_text.as_str(), min_text.as_str(), max_text.as_str()),
        ("6 levels", "3 levels", "8 levels")
    );
    let ParamView::Segmented {
        key,
        label,
        options,
        help,
        ..
    } = &method.params[1]
    else {
        panic!("the Activity window control");
    };
    assert_eq!(*key, ParamKey::ActivityWindow);
    assert_eq!(label, "Activity window");
    let segments: Vec<_> = options
        .iter()
        .map(|o| (o.label.as_str(), o.value, o.selected))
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

fn modified_flags(method: &MethodView) -> Vec<(ParamKey, bool)> {
    method
        .params
        .iter()
        .map(|p| match p {
            ParamView::Slider { key, modified, .. }
            | ParamView::Segmented { key, modified, .. } => (*key, *modified),
        })
        .collect()
}

#[test]
fn api_modified_param_dot_and_reset_enabled() {
    let dir = temp_dir("api_wiz_modified");
    let mut stacker = open_wizard(&dir);
    to_method(&mut stacker);
    let (_, method) = method_view(&stacker);
    assert!(modified_flags(&method).iter().all(|(_, m)| !m));
    assert!(!method.reset.enabled, "every setting is at its default");

    // Wizard AC 9: only the changed parameter gets the dot.
    let mut settings = StackSettings::default();
    settings.depth_map.smoothing_radius = 20;
    stacker.session.wizard_mut().unwrap().set_settings(settings);
    let (_, method) = method_view(&stacker);
    assert_eq!(
        modified_flags(&method),
        [
            (ParamKey::SmoothingRadius, true),
            (ParamKey::TransitionWidth, false)
        ]
    );
    assert!(method.reset.enabled);

    // A pyramid parameter, and a transform change alone, enable Reset too.
    let mut settings = StackSettings {
        method: MethodChoice::Pyramid,
        ..StackSettings::default()
    };
    settings.pyramid.activity_window = 5;
    stacker.session.wizard_mut().unwrap().set_settings(settings);
    let (_, method) = method_view(&stacker);
    assert_eq!(
        modified_flags(&method),
        [
            (ParamKey::PyramidLevels, false),
            (ParamKey::ActivityWindow, true)
        ]
    );
    assert!(method.reset.enabled);

    let settings = StackSettings {
        transform: crate::align::model::TransformMode::Similarity,
        ..StackSettings::default()
    };
    stacker.session.wizard_mut().unwrap().set_settings(settings);
    let (_, method) = method_view(&stacker);
    assert!(modified_flags(&method).iter().all(|(_, m)| !m));
    assert!(method.reset.enabled, "a non-default alignment is a change");
}

#[test]
fn api_reset_restores_defaults() {
    let dir = temp_dir("api_wiz_reset");
    let mut stacker = open_wizard(&dir);
    to_method(&mut stacker);
    let (_, fresh) = method_view(&stacker);

    let mut settings = StackSettings {
        transform: crate::align::model::TransformMode::Perspective,
        method: MethodChoice::Pyramid,
        ..StackSettings::default()
    };
    settings.pyramid.levels = 4;
    settings.depth_map.transition_width = 2.5;
    stacker.session.wizard_mut().unwrap().set_settings(settings);
    let (_, changed) = method_view(&stacker);
    assert_ne!(changed, fresh);

    // What Reset applies (Wizard AC 10): the defaults of transform, method
    // and every parameter, so the Method step reads as it opened.
    stacker
        .session
        .wizard_mut()
        .unwrap()
        .set_settings(StackSettings::default());
    let (_, reset) = method_view(&stacker);
    assert_eq!(reset, fresh);
    assert!(!reset.reset.enabled);
}

#[test]
fn api_wizard_copy_matches_spec() {
    let dir = temp_dir("api_wiz_copy");
    let mut stacker = open_wizard(&dir);
    to_method(&mut stacker);
    let (_, method) = method_view(&stacker);

    // Wizard AC 7 and 13: the sentences the spec writes, character for character.
    let labels: Vec<_> = method
        .alignment
        .options
        .iter()
        .map(|o| o.description.as_str())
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
    let ParamView::Slider { help, .. } = &method.params[0] else {
        panic!("a slider");
    };
    assert_eq!(
        help,
        "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges."
    );
    let ParamView::Slider { help, .. } = &method.params[1] else {
        panic!("a slider");
    };
    assert_eq!(
        help,
        "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp."
    );

    // One group reads singular.
    let mut one = open_wizard(&temp_dir("api_wiz_copy_one"));
    one.session.close_wizard().unwrap();
    one.execute(Command::SetGroupChecked {
        group: GroupId(2),
        checked: false,
    })
    .unwrap();
    one.session.open_wizard().unwrap();
    to_method(&mut one);
    let (view, method) = method_view(&one);
    assert_eq!(view.subtitle, "1 group · 4 frames · 16-bit TIFF");
    assert_eq!(
        method.intro,
        "These settings apply to the group in this batch."
    );
}
