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

/// Builds the wizard view: the shell, the Frames step and the Method step. The Processing step comes from `ProcessingPresenter`.
pub struct WizardPresenter;

impl WizardPresenter {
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

    /// `over`: the batch ended, so the Processing step is checked too.
    fn steps(current: Step, over: bool) -> Vec<StepView> {
        let labels = [
            WizardText::STEP_FRAMES,
            WizardText::STEP_METHOD,
            WizardText::STEP_PROCESSING,
        ];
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
                        let index_label = WizardText::frame_index(i + 1);
                        let broken = f
                            .decode_error
                            .is_some()
                            .then(|| WizardText::CANT_DECODE.to_owned());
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
                    summary: WizardText::frames_on(g.frames.len(), on),
                    error: (on < 2).then(|| WizardText::needs_two_frames(&g.name)),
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
            intro: WizardText::FRAMES_INTRO.into(),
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
                text: WizardText::frames_will_be_stacked(on),
                tone: Tone::Neutral,
                kind: MessageKind::Info,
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

    fn method_footer() -> FooterView {
        FooterView {
            message: Some(MessageView {
                text: WizardText::OUTPUT_NOTE.into(),
                tone: Tone::Neutral,
                kind: MessageKind::Info,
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
        let transforms = WizardText::TRANSFORM_CHOICES;
        let fusions = WizardText::FUSION_CHOICES;
        MethodView {
            intro: WizardText::method_intro(wizard.groups().len()),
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
                        selected: Self::transform_mode(key) == s.transform,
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
                        selected: Self::method_choice(key) == s.method,
                    })
                    .collect(),
            },
            params: Self::params(s),
        }
    }

    fn params(s: &StackSettings) -> Vec<ParamView> {
        match s.method {
            MethodChoice::DepthMap => Self::depth_map_controls(s),
            MethodChoice::Pyramid => Self::pyramid_controls(s),
        }
    }

    /// The sliders of the depth map method: smoothing radius and transition width.
    fn depth_map_controls(settings: &StackSettings) -> Vec<ParamView> {
        let defaults = DepthMapParameters::default();
        let radius = DepthMapParameters::RADIUS_RANGE;
        let width = DepthMapParameters::TRANSITION_RANGE;
        vec![
            ParamView::Slider {
                key: ParamKey::SmoothingRadius,
                label: WizardText::SMOOTHING_RADIUS.into(),
                value: settings.depth_map.smoothing_radius as f64,
                min: *radius.start() as f64,
                max: *radius.end() as f64,
                step: 1.0,
                value_text: WizardText::pixels(settings.depth_map.smoothing_radius),
                min_text: WizardText::pixels(*radius.start()),
                max_text: WizardText::pixels(*radius.end()),
                help: WizardText::SMOOTHING_RADIUS_HELP.into(),
                modified: settings.depth_map.smoothing_radius != defaults.smoothing_radius,
            },
            ParamView::Slider {
                key: ParamKey::TransitionWidth,
                label: WizardText::TRANSITION_WIDTH.into(),
                value: settings.depth_map.transition_width as f64,
                min: *width.start() as f64,
                max: *width.end() as f64,
                step: 0.1,
                value_text: WizardText::frames_wide(settings.depth_map.transition_width),
                min_text: WizardText::frames_wide(*width.start()),
                max_text: WizardText::frames_wide(*width.end()),
                help: WizardText::TRANSITION_WIDTH_HELP.into(),
                modified: settings.depth_map.transition_width != defaults.transition_width,
            },
        ]
    }

    /// The controls of the pyramid method: levels and activity window.
    fn pyramid_controls(settings: &StackSettings) -> Vec<ParamView> {
        let defaults = PyramidParameters::default();
        let levels = PyramidParameters::LEVELS_RANGE;
        vec![
            ParamView::Slider {
                key: ParamKey::PyramidLevels,
                label: WizardText::LEVELS.into(),
                value: settings.pyramid.levels as f64,
                min: *levels.start() as f64,
                max: *levels.end() as f64,
                step: 1.0,
                value_text: WizardText::levels(settings.pyramid.levels),
                min_text: WizardText::levels(*levels.start()),
                max_text: WizardText::levels(*levels.end()),
                help: WizardText::LEVELS_HELP.into(),
                modified: settings.pyramid.levels != defaults.levels,
            },
            ParamView::Segmented {
                key: ParamKey::ActivityWindow,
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
