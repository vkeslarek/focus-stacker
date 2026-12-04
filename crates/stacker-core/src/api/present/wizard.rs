//! The wizard shell, the Frames step and the Method step (Wizard AC 1-10).
//! Processing comes from `processing`.

use super::{processing, text};
use crate::align::model::TransformMode;
use crate::api::shell::Shell;
use crate::api::view::*;
use crate::session::Session;
use crate::stack::settings::{DepthMapParams, MethodChoice, PyramidParams, StackSettings};
use crate::wizard::{Step, Wizard};
use std::path::Path;

/// The wizard as it shows now; `None` while it is closed.
pub(in crate::api) fn wizard(
    session: &Session,
    shell: &Shell,
    home: Option<&Path>,
) -> Option<WizardView> {
    let wizard = session.wizard()?;
    let frame_count: usize = wizard.groups().iter().map(|g| g.frames.len()).sum();
    let mut over = false;
    let (step, body, footer) = match wizard.step() {
        Step::Frames => (
            WizardStep::Frames,
            WizardBody::Frames(frames(session, wizard)),
            frames_footer(wizard),
        ),
        Step::Method => (
            WizardStep::Method,
            WizardBody::Method(method(wizard)),
            method_footer(),
        ),
        Step::Processing => {
            let parts = processing::parts(session, shell, home)?;
            over = parts.over;
            (
                WizardStep::Processing,
                WizardBody::Processing(parts.body),
                parts.footer,
            )
        }
    };
    let running = wizard.step() == Step::Processing && !over;
    Some(WizardView {
        title: text::WIZARD_TITLE.into(),
        subtitle: text::wizard_subtitle(wizard.groups().len(), frame_count),
        steps: steps(wizard.step(), over),
        step,
        minimized: shell.wizard_minimized,
        header_action: if running {
            HeaderAction::Minimize(ActionView {
                label: text::MINIMIZE_TO_BAR.into(),
                enabled: true,
                tooltip: None,
            })
        } else {
            HeaderAction::Close(ActionView {
                label: text::CLOSE.into(),
                enabled: wizard.can_close() || over,
                tooltip: None,
            })
        },
        body,
        footer,
    })
}

/// `over`: the batch ended, so the Processing step is checked too.
fn steps(current: Step, over: bool) -> Vec<StepView> {
    let labels = [text::STEP_FRAMES, text::STEP_METHOD, text::STEP_PROCESSING];
    Step::ALL
        .iter()
        .zip(labels)
        .enumerate()
        .map(|(i, (step, label))| StepView {
            number: i as u8 + 1,
            label: label.into(),
            state: match (*step as u8).cmp(&(current as u8)) {
                std::cmp::Ordering::Less => StepState::Done,
                std::cmp::Ordering::Equal if over => StepState::Done,
                std::cmp::Ordering::Equal => StepState::Current,
                std::cmp::Ordering::Greater => StepState::Upcoming,
            },
        })
        .collect()
}

fn button(action: FooterAction, label: &str, enabled: bool, emphasis: Emphasis) -> FooterButton {
    FooterButton {
        action,
        label: label.into(),
        enabled,
        emphasis,
    }
}

// ---- Frames ----

fn frames(session: &Session, wizard: &Wizard) -> FramesView {
    let library = session.library();
    let quick = |label: &str| ActionView {
        label: label.into(),
        enabled: true,
        tooltip: None,
    };
    let groups = wizard
        .groups()
        .iter()
        .map(|g| {
            let on = g.frames.iter().filter(|f| f.included).count();
            let cards = g
                .frames
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let name = library
                        .item(f.item)
                        .map_or_else(String::new, |it| it.file_name.clone());
                    let index_label = text::frame_index(i + 1);
                    let broken = f
                        .decode_error
                        .is_some()
                        .then(|| text::CANT_DECODE.to_owned());
                    let state = match (&broken, f.included) {
                        (Some(why), _) => why.as_str(),
                        (None, true) => "on",
                        (None, false) => "off",
                    };
                    FrameCardView {
                        item: f.item,
                        accessible_label: format!("{index_label} {name}, {state}"),
                        index_label,
                        name,
                        on: f.included,
                        enabled: broken.is_none(),
                        broken,
                    }
                })
                .collect();
            FrameGroupView {
                group: g.id,
                title: g.name.clone(),
                summary: text::frames_on(g.frames.len(), on),
                error: (on < 2).then(|| text::needs_two_frames(&g.name)),
                quick_actions: vec![
                    quick(text::ALL_ON),
                    quick(text::ALL_OFF),
                    quick(text::INVERT),
                ],
                frames: cards,
            }
        })
        .collect();
    FramesView {
        intro: text::FRAMES_INTRO.into(),
        groups,
    }
}

fn frames_footer(wizard: &Wizard) -> FooterView {
    let blocked = wizard.next_blocked();
    let on: usize = wizard
        .groups()
        .iter()
        .map(|g| g.frames.iter().filter(|f| f.included).count())
        .sum();
    let message = match &blocked {
        Some(why) => MessageView {
            text: why.clone(),
            tone: Tone::Danger,
            kind: MessageKind::Error,
        },
        None => MessageView {
            text: text::frames_will_be_stacked(on),
            tone: Tone::Neutral,
            kind: MessageKind::Info,
        },
    };
    FooterView {
        message: Some(message),
        buttons: vec![button(
            FooterAction::Next,
            text::NEXT,
            blocked.is_none(),
            Emphasis::Primary,
        )],
    }
}

// ---- Method ----

fn method_footer() -> FooterView {
    FooterView {
        message: Some(MessageView {
            text: text::OUTPUT_NOTE.into(),
            tone: Tone::Neutral,
            kind: MessageKind::Info,
        }),
        buttons: vec![
            button(FooterAction::Back, text::BACK, true, Emphasis::Normal),
            button(
                FooterAction::Start,
                text::START_STACKING,
                true,
                Emphasis::Primary,
            ),
        ],
    }
}

pub(in crate::api) fn transform_mode(choice: TransformChoice) -> TransformMode {
    match choice {
        TransformChoice::Auto => TransformMode::Auto,
        TransformChoice::Reposition => TransformMode::Reposition,
        TransformChoice::ScaleTranslation => TransformMode::ScaleTranslation,
        TransformChoice::Similarity => TransformMode::Similarity,
        TransformChoice::Perspective => TransformMode::Perspective,
    }
}

pub(in crate::api) fn method_choice(choice: FusionChoice) -> MethodChoice {
    match choice {
        FusionChoice::DepthMap => MethodChoice::DepthMap,
        FusionChoice::Pyramid => MethodChoice::Pyramid,
    }
}

fn method(wizard: &Wizard) -> MethodView {
    let s = wizard.settings();
    let defaults = StackSettings::default();
    let modified = !(s.transform == defaults.transform
        && s.method == defaults.method
        && s.depth_map == defaults.depth_map
        && s.pyramid == defaults.pyramid);
    let transforms = [
        (TransformChoice::Auto, text::TRANSFORM_AUTO),
        (TransformChoice::Reposition, text::TRANSFORM_REPOSITION),
        (TransformChoice::ScaleTranslation, text::TRANSFORM_SCALE),
        (TransformChoice::Similarity, text::TRANSFORM_SIMILARITY),
        (TransformChoice::Perspective, text::TRANSFORM_PERSPECTIVE),
    ];
    let fusions = [
        (FusionChoice::DepthMap, text::FUSION_DEPTH_MAP),
        (FusionChoice::Pyramid, text::FUSION_PYRAMID),
    ];
    MethodView {
        intro: text::method_intro(wizard.groups().len()),
        reset: ActionView {
            label: text::RESET_TO_DEFAULTS.into(),
            enabled: modified,
            tooltip: None,
        },
        alignment: ChoiceGroupView {
            title: text::ALIGNMENT.into(),
            description: text::ALIGNMENT_DESCRIPTION.into(),
            options: transforms
                .into_iter()
                .map(|(key, (label, description))| ChoiceView {
                    key,
                    label: label.into(),
                    description: description.into(),
                    default_label: (transform_mode(key) == defaults.transform)
                        .then(|| text::DEFAULT.into()),
                    selected: transform_mode(key) == s.transform,
                })
                .collect(),
        },
        fusion: ChoiceGroupView {
            title: text::FUSION.into(),
            description: text::FUSION_DESCRIPTION.into(),
            options: fusions
                .into_iter()
                .map(|(key, (label, description))| ChoiceView {
                    key,
                    label: label.into(),
                    description: description.into(),
                    default_label: (method_choice(key) == defaults.method)
                        .then(|| text::DEFAULT.into()),
                    selected: method_choice(key) == s.method,
                })
                .collect(),
        },
        params: params(s),
    }
}

fn params(s: &StackSettings) -> Vec<ParamView> {
    match s.method {
        MethodChoice::DepthMap => {
            let d = DepthMapParams::default();
            let radius = DepthMapParams::RADIUS_RANGE;
            let width = DepthMapParams::TRANSITION_RANGE;
            vec![
                ParamView::Slider {
                    key: ParamKey::SmoothingRadius,
                    label: text::SMOOTHING_RADIUS.into(),
                    value: s.depth_map.smoothing_radius as f64,
                    min: *radius.start() as f64,
                    max: *radius.end() as f64,
                    step: 1.0,
                    value_text: text::pixels(s.depth_map.smoothing_radius),
                    min_text: text::pixels(*radius.start()),
                    max_text: text::pixels(*radius.end()),
                    help: text::SMOOTHING_RADIUS_HELP.into(),
                    modified: s.depth_map.smoothing_radius != d.smoothing_radius,
                },
                ParamView::Slider {
                    key: ParamKey::TransitionWidth,
                    label: text::TRANSITION_WIDTH.into(),
                    value: s.depth_map.transition_width as f64,
                    min: *width.start() as f64,
                    max: *width.end() as f64,
                    step: 0.1,
                    value_text: text::frames_wide(s.depth_map.transition_width),
                    min_text: text::frames_wide(*width.start()),
                    max_text: text::frames_wide(*width.end()),
                    help: text::TRANSITION_WIDTH_HELP.into(),
                    modified: s.depth_map.transition_width != d.transition_width,
                },
            ]
        }
        MethodChoice::Pyramid => {
            let d = PyramidParams::default();
            let levels = PyramidParams::LEVELS_RANGE;
            vec![
                ParamView::Slider {
                    key: ParamKey::PyramidLevels,
                    label: text::LEVELS.into(),
                    value: s.pyramid.levels as f64,
                    min: *levels.start() as f64,
                    max: *levels.end() as f64,
                    step: 1.0,
                    value_text: text::levels(s.pyramid.levels),
                    min_text: text::levels(*levels.start()),
                    max_text: text::levels(*levels.end()),
                    help: text::LEVELS_HELP.into(),
                    modified: s.pyramid.levels != d.levels,
                },
                ParamView::Segmented {
                    key: ParamKey::ActivityWindow,
                    label: text::ACTIVITY_WINDOW.into(),
                    options: PyramidParams::ACTIVITY_WINDOWS
                        .iter()
                        .map(|&w| SegmentView {
                            label: text::window_option(w),
                            value: w as f64,
                            selected: w == s.pyramid.activity_window,
                        })
                        .collect(),
                    help: text::ACTIVITY_WINDOW_HELP.into(),
                    modified: s.pyramid.activity_window != d.activity_window,
                },
            ]
        }
    }
}
