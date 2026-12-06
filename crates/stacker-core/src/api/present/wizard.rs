//! The wizard shell, the Frames step and the Method step (Wizard AC 1-10).
//! Processing comes from `processing`.

use super::processing::ProcessingPresenter;
use super::text::{DialogText, WizardText};
use crate::align::model::TransformMode;
use crate::api::shell::Shell;
use crate::api::view::*;
use crate::session::Session;
use crate::stack::settings::{DepthMapParameters, MethodChoice, PyramidParameters, StackSettings};
use crate::wizard::{Step, Wizard};
use std::path::Path;

/// Builds the wizard view: the shell, the Frames step and the Method step. The Processing step
/// comes from `ProcessingPresenter`.
pub struct WizardPresenter;

impl WizardPresenter {
    /// The wizard as it shows now; `None` while it is closed.
    pub(in crate::api) fn wizard(
        session: &Session,
        shell: &Shell,
        home: Option<&Path>,
    ) -> Option<WizardView> {
        let wizard = session.wizard()?;
        let frame_count: usize = wizard.groups().iter().map(|group| group.frames.len()).sum();
        let mut over = false;
        let (step, body, footer) = match wizard.step() {
            Step::Frames => (
                WizardStep::Frames,
                WizardBody::Frames(Self::frames(session, wizard)),
                Self::frames_footer(wizard),
            ),
            Step::Method => (
                WizardStep::Method,
                WizardBody::Method(Self::method(wizard)),
                Self::method_footer(),
            ),
            Step::Processing => {
                let parts = ProcessingPresenter::parts(session, shell, home)?;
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
            title: WizardText::WIZARD_TITLE.into(),
            subtitle: WizardText::wizard_subtitle(wizard.groups().len(), frame_count),
            steps: Self::steps(wizard.step(), over),
            step,
            minimized: shell.wizard_minimized,
            header_action: if running {
                HeaderAction::Minimize(ActionView {
                    label: WizardText::MINIMIZE_TO_BAR.into(),
                    enabled: true,
                    tooltip: None,
                })
            } else {
                HeaderAction::Close(ActionView {
                    label: DialogText::CLOSE.into(),
                    enabled: wizard.can_close() || over,
                    tooltip: None,
                })
            },
            body,
            footer,
        })
    }

    /// `finished`: the batch ended, so the Processing step is checked too.
    fn steps(current: Step, finished: bool) -> Vec<StepView> {
        let labels = [
            WizardText::STEP_FRAMES,
            WizardText::STEP_METHOD,
            WizardText::STEP_PROCESSING,
        ];
        Step::ALL
            .iter()
            .zip(labels)
            .enumerate()
            .map(|(position, (step, label))| StepView {
                number: position as u8 + 1,
                label: label.into(),
                state: match (*step as u8).cmp(&(current as u8)) {
                    std::cmp::Ordering::Less => StepState::Done,
                    std::cmp::Ordering::Equal if finished => StepState::Done,
                    std::cmp::Ordering::Equal => StepState::Current,
                    std::cmp::Ordering::Greater => StepState::Upcoming,
                },
            })
            .collect()
    }

    /// A footer button.
    fn button(
        action: FooterAction,
        label: &str,
        enabled: bool,
        emphasis: Emphasis,
    ) -> FooterButton {
        FooterButton {
            action,
            label: label.into(),
            enabled,
            emphasis,
        }
    }

    // ---- Frames ----

    /// The Frames step: one entry per group with a card per frame.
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
            .map(|group| {
                let on = group.frames.iter().filter(|frame| frame.included).count();
                let cards = group
                    .frames
                    .iter()
                    .enumerate()
                    .map(|(position, frame)| {
                        let name = library
                            .item(frame.item)
                            .map_or_else(String::new, |item| item.file_name.clone());
                        let index_label = WizardText::frame_index(position + 1);
                        let broken = frame
                            .decode_error
                            .is_some()
                            .then(|| WizardText::CANNOT_DECODE.to_owned());
                        let state = match (&broken, frame.included) {
                            (Some(why), _) => why.as_str(),
                            (None, true) => "on",
                            (None, false) => "off",
                        };
                        FrameCardView {
                            item: frame.item,
                            accessible_label: format!("{index_label} {name}, {state}"),
                            index_label,
                            name,
                            on: frame.included,
                            enabled: broken.is_none(),
                            broken,
                        }
                    })
                    .collect();
                FrameGroupView {
                    group: group.id,
                    title: group.name.clone(),
                    summary: WizardText::frames_on(group.frames.len(), on),
                    error: (on < 2).then(|| WizardText::needs_two_frames(&group.name)),
                    quick_actions: vec![
                        quick(WizardText::ALL_ON),
                        quick(WizardText::ALL_OFF),
                        quick(WizardText::INVERT),
                    ],
                    frames: cards,
                }
            })
            .collect();
        FramesView {
            introduction: WizardText::FRAMES_INTRODUCTION.into(),
            groups,
        }
    }

    /// The footer of the Frames step: a message and the Next button, which is disabled while the
    /// step is blocked.
    fn frames_footer(wizard: &Wizard) -> FooterView {
        let blocked = wizard.next_blocked();
        let on: usize = wizard
            .groups()
            .iter()
            .map(|group| group.frames.iter().filter(|frame| frame.included).count())
            .sum();
        let message = match &blocked {
            Some(why) => MessageView {
                text: why.clone(),
                tone: Tone::Danger,
                kind: MessageKind::Error,
            },
            None => MessageView {
                text: WizardText::frames_will_be_stacked(on),
                tone: Tone::Neutral,
                kind: MessageKind::Information,
            },
        };
        FooterView {
            message: Some(message),
            buttons: vec![Self::button(
                FooterAction::Next,
                WizardText::NEXT,
                blocked.is_none(),
                Emphasis::Primary,
            )],
        }
    }

    // ---- Method ----

    /// The footer of the Method step: the output note and the Back and Start buttons.
    fn method_footer() -> FooterView {
        FooterView {
            message: Some(MessageView {
                text: WizardText::OUTPUT_NOTE.into(),
                tone: Tone::Neutral,
                kind: MessageKind::Information,
            }),
            buttons: vec![
                Self::button(FooterAction::Back, WizardText::BACK, true, Emphasis::Normal),
                Self::button(
                    FooterAction::Start,
                    WizardText::START_STACKING,
                    true,
                    Emphasis::Primary,
                ),
            ],
        }
    }

    /// The core transform mode of the user's choice.
    pub(in crate::api) fn transform_mode(choice: TransformChoice) -> TransformMode {
        match choice {
            TransformChoice::Auto => TransformMode::Auto,
            TransformChoice::Reposition => TransformMode::Reposition,
            TransformChoice::ScaleTranslation => TransformMode::ScaleTranslation,
            TransformChoice::Similarity => TransformMode::Similarity,
            TransformChoice::Perspective => TransformMode::Perspective,
        }
    }

    /// The core fusion method of the user's choice.
    pub(in crate::api) fn method_choice(choice: FusionChoice) -> MethodChoice {
        match choice {
            FusionChoice::DepthMap => MethodChoice::DepthMap,
            FusionChoice::Pyramid => MethodChoice::Pyramid,
        }
    }

    /// The Method step: the alignment and fusion choices and the controls of the chosen fusion.
    fn method(wizard: &Wizard) -> MethodView {
        let settings = wizard.settings();
        let defaults = StackSettings::default();
        let modified = !(settings.transform == defaults.transform
            && settings.method == defaults.method
            && settings.depth_map == defaults.depth_map
            && settings.pyramid == defaults.pyramid);
        let transforms = WizardText::TRANSFORM_CHOICES;
        let fusions = WizardText::FUSION_CHOICES;
        MethodView {
            introduction: WizardText::method_introduction(wizard.groups().len()),
            reset: ActionView {
                label: WizardText::RESET_TO_DEFAULTS.into(),
                enabled: modified,
                tooltip: None,
            },
            alignment: ChoiceGroupView {
                title: WizardText::ALIGNMENT.into(),
                description: WizardText::ALIGNMENT_DESCRIPTION.into(),
                options: transforms
                    .into_iter()
                    .map(|(key, (label, description))| ChoiceView {
                        key,
                        label: label.into(),
                        description: description.into(),
                        default_label: (Self::transform_mode(key) == defaults.transform)
                            .then(|| WizardText::DEFAULT.into()),
                        selected: Self::transform_mode(key) == settings.transform,
                    })
                    .collect(),
            },
            fusion: ChoiceGroupView {
                title: WizardText::FUSION.into(),
                description: WizardText::FUSION_DESCRIPTION.into(),
                options: fusions
                    .into_iter()
                    .map(|(key, (label, description))| ChoiceView {
                        key,
                        label: label.into(),
                        description: description.into(),
                        default_label: (Self::method_choice(key) == defaults.method)
                            .then(|| WizardText::DEFAULT.into()),
                        selected: Self::method_choice(key) == settings.method,
                    })
                    .collect(),
            },
            parameters: Self::parameters(settings),
        }
    }

    /// The controls of the chosen fusion method.
    fn parameters(settings: &StackSettings) -> Vec<ParameterView> {
        match settings.method {
            MethodChoice::DepthMap => Self::depth_map_controls(settings),
            MethodChoice::Pyramid => Self::pyramid_controls(settings),
        }
    }

    /// The sliders of the depth map method: smoothing radius and transition width.
    fn depth_map_controls(settings: &StackSettings) -> Vec<ParameterView> {
        let defaults = DepthMapParameters::default();
        let radius = DepthMapParameters::RADIUS_RANGE;
        let width = DepthMapParameters::TRANSITION_RANGE;
        vec![
            ParameterView::Slider {
                key: ParameterKey::SmoothingRadius,
                label: WizardText::SMOOTHING_RADIUS.into(),
                value: settings.depth_map.smoothing_radius as f64,
                minimum: *radius.start() as f64,
                maximum: *radius.end() as f64,
                step: 1.0,
                value_text: WizardText::pixels(settings.depth_map.smoothing_radius),
                minimum_text: WizardText::pixels(*radius.start()),
                maximum_text: WizardText::pixels(*radius.end()),
                help: WizardText::SMOOTHING_RADIUS_HELP.into(),
                modified: settings.depth_map.smoothing_radius != defaults.smoothing_radius,
            },
            ParameterView::Slider {
                key: ParameterKey::TransitionWidth,
                label: WizardText::TRANSITION_WIDTH.into(),
                value: settings.depth_map.transition_width as f64,
                minimum: *width.start() as f64,
                maximum: *width.end() as f64,
                step: 0.1,
                value_text: WizardText::frames_wide(settings.depth_map.transition_width),
                minimum_text: WizardText::frames_wide(*width.start()),
                maximum_text: WizardText::frames_wide(*width.end()),
                help: WizardText::TRANSITION_WIDTH_HELP.into(),
                modified: settings.depth_map.transition_width != defaults.transition_width,
            },
        ]
    }

    /// The controls of the pyramid method: levels and activity window.
    fn pyramid_controls(settings: &StackSettings) -> Vec<ParameterView> {
        let defaults = PyramidParameters::default();
        let levels = PyramidParameters::LEVELS_RANGE;
        vec![
            ParameterView::Slider {
                key: ParameterKey::PyramidLevels,
                label: WizardText::LEVELS.into(),
                value: settings.pyramid.levels as f64,
                minimum: *levels.start() as f64,
                maximum: *levels.end() as f64,
                step: 1.0,
                value_text: WizardText::levels(settings.pyramid.levels),
                minimum_text: WizardText::levels(*levels.start()),
                maximum_text: WizardText::levels(*levels.end()),
                help: WizardText::LEVELS_HELP.into(),
                modified: settings.pyramid.levels != defaults.levels,
            },
            ParameterView::Segmented {
                key: ParameterKey::ActivityWindow,
                label: WizardText::ACTIVITY_WINDOW.into(),
                options: PyramidParameters::ACTIVITY_WINDOWS
                    .iter()
                    .map(|&window| SegmentView {
                        label: WizardText::window_option(window),
                        value: window as f64,
                        selected: window == settings.pyramid.activity_window,
                    })
                    .collect(),
                help: WizardText::ACTIVITY_WINDOW_HELP.into(),
                modified: settings.pyramid.activity_window != defaults.activity_window,
            },
        ]
    }
}
