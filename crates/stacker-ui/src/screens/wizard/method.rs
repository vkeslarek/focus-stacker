//! `MethodStep`: Reset, the Alignment and Fusion choices and the parameters
//! of the chosen fusion (SCRW-02, Wizard AC 7-10). Local state: one
//! `SliderState` per slider, kept in step with the core's value.

use crate::dispatch::Dispatch;
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div, px,
};
use stacker_core::api::{
    ChoiceGroupView, Command, FusionChoice, MethodView, ParamKey, ParamView, TransformChoice,
};
use std::fmt::Debug;
use ui_kit::theme::Tone;
use ui_kit::{
    Button, ButtonSize, ButtonVariant, Card, ChoiceCardGroup, ChoiceCards, ChoiceOption, Divider,
    IconName, RadioCardGroup, Segment, SegmentedControl, SliderField, Text, TextStyle,
};

/// The element ID of a parameter's control.
fn param_id(key: ParamKey) -> &'static str {
    match key {
        ParamKey::SmoothingRadius => "param-smoothing-radius",
        ParamKey::TransitionWidth => "param-transition-width",
        ParamKey::PyramidLevels => "param-pyramid-levels",
        ParamKey::ActivityWindow => "param-activity-window",
    }
}

fn options<K: Debug>(group: &ChoiceGroupView<K>) -> Vec<ChoiceOption> {
    group
        .options
        .iter()
        .map(|o| {
            let option = ChoiceOption::new(
                format!("{:?}", o.key),
                o.label.clone(),
                o.description.clone(),
            );
            match &o.default_label {
                Some(word) => option.default_label(word.clone()),
                None => option,
            }
        })
        .collect()
}

fn chosen<K: Debug>(group: &ChoiceGroupView<K>) -> Option<SharedString> {
    group
        .options
        .iter()
        .find(|o| o.selected)
        .map(|o| format!("{:?}", o.key).into())
}

fn pick<K: Debug + Clone>(group: &ChoiceGroupView<K>, value: &str) -> Option<K> {
    group
        .options
        .iter()
        .find(|o| format!("{:?}", o.key) == value)
        .map(|o| o.key.clone())
}

/// The Method step. A view the wizard holds and feeds with `set_view`. IDs:
/// `method-step`, `reset-defaults`, the groups `alignment` and `fusion`
/// (options `(group, "<Key>")`), the sliders `param-<name>` and the segmented
/// control `param-activity-window`.
pub struct MethodStep {
    view: Option<MethodView>,
    sliders: Vec<(ParamKey, Entity<SliderState>)>,
    subscriptions: Vec<Subscription>,
    dispatch: Dispatch,
}

impl MethodStep {
    /// An empty step; `set_view` fills it.
    pub fn new(dispatch: Dispatch) -> Self {
        Self {
            view: None,
            sliders: Vec::new(),
            subscriptions: Vec::new(),
            dispatch,
        }
    }

    /// Shows `view`: each slider moves to the value the core settled on.
    pub fn set_view(&mut self, view: &MethodView, window: &mut Window, cx: &mut Context<Self>) {
        for param in &view.params {
            let ParamView::Slider {
                key,
                value,
                min,
                max,
                step,
                ..
            } = param
            else {
                continue;
            };
            match self.sliders.iter().find(|(k, _)| k == key) {
                Some((_, state)) => {
                    let current = match state.read(cx).value() {
                        SliderValue::Single(v) => v,
                        SliderValue::Range(_, end) => end,
                    };
                    if (f64::from(current) - value).abs() > 1e-6 {
                        let v = *value as f32;
                        state.update(cx, |s, cx| s.set_value(v, window, cx));
                    }
                }
                None => {
                    let state = cx.new(|_| {
                        SliderState::new()
                            .min(*min as f32)
                            .max(*max as f32)
                            .step(*step as f32)
                            .default_value(*value as f32)
                    });
                    let (dispatch, key) = (self.dispatch.clone(), *key);
                    self.subscriptions.push(cx.subscribe_in(
                        &state,
                        window,
                        move |_: &mut Self, _, event: &SliderEvent, window, cx| {
                            if let SliderEvent::Change(v) = event {
                                let v = match v {
                                    SliderValue::Single(v) => *v,
                                    SliderValue::Range(_, end) => *end,
                                };
                                dispatch(
                                    Command::SetParam {
                                        key,
                                        value: f64::from(v),
                                    },
                                    window,
                                    cx,
                                );
                            }
                        },
                    ));
                    self.sliders.push((key, state));
                }
            }
        }
        if self.view.as_ref() != Some(view) {
            self.view = Some(view.clone());
            cx.notify();
        }
    }
}

impl Render for MethodStep {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let step = div()
            .id("method-step")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(24.0));
        let Some(view) = &self.view else {
            return step;
        };
        let dispatch = self.dispatch.clone();

        let reset = {
            let dispatch = dispatch.clone();
            Button::new("reset-defaults", view.reset.label.clone())
                .icon(IconName::Reset)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Sm)
                .disabled(!view.reset.enabled)
                .on_click(move |_, window, cx| dispatch(Command::ResetParams, window, cx))
        };
        let intro = div()
            .flex()
            .items_center()
            .justify_between()
            .child(Text::new(TextStyle::Body, view.intro.clone()).tone(Tone::Muted))
            .child(reset);

        let alignment = {
            let (group, dispatch) = (view.alignment.clone(), dispatch.clone());
            let choices = RadioCardGroup::new("alignment")
                .options(options(&group))
                .on_change(move |value, window, cx| {
                    if let Some(choice) = pick::<TransformChoice>(&group, value) {
                        dispatch(Command::SetTransform(choice), window, cx);
                    }
                });
            let choices = match chosen(&view.alignment) {
                Some(value) => choices.selected(value),
                None => choices,
            };
            Card::new("alignment-card").child(section(
                &view.alignment.title,
                &view.alignment.description,
                choices,
            ))
        };

        let fusion = {
            let (group, dispatch) = (view.fusion.clone(), dispatch.clone());
            let choices = ChoiceCardGroup::new("fusion")
                .options(options(&group))
                .on_change(move |value, window, cx| {
                    if let Some(choice) = pick::<FusionChoice>(&group, value) {
                        dispatch(Command::SetFusion(choice), window, cx);
                    }
                });
            let choices = match chosen(&view.fusion) {
                Some(value) => choices.selected(value),
                None => choices,
            };
            let mut body = section(&view.fusion.title, &view.fusion.description, choices)
                .child(Divider::horizontal());
            for param in &view.params {
                body = body.child(self.param(param));
            }
            Card::new("fusion-card").child(body)
        };

        step.child(intro).child(alignment).child(fusion)
    }
}

fn section(title: &str, description: &str, choices: impl IntoElement) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(Text::new(TextStyle::Section, title.to_owned()))
        .child(Text::new(TextStyle::Caption, description.to_owned()).tone(Tone::Muted))
        .child(choices)
}

impl MethodStep {
    fn param(&self, param: &ParamView) -> gpui_kit::AnyElement {
        match param {
            ParamView::Slider {
                key,
                label,
                value_text,
                min_text,
                max_text,
                help,
                modified,
                ..
            } => match self.sliders.iter().find(|(k, _)| k == key) {
                Some((_, state)) => {
                    SliderField::new(param_id(*key), state, label.clone(), value_text.clone())
                        .range(min_text.clone(), max_text.clone())
                        .help(help.clone())
                        .modified(*modified)
                        .into_any_element()
                }
                None => div().into_any_element(),
            },
            ParamView::Segmented {
                key,
                label,
                options,
                help,
                modified,
            } => {
                let (dispatch, key) = (self.dispatch.clone(), *key);
                let mut control = SegmentedControl::new(param_id(key)).options(
                    options
                        .iter()
                        .map(|o| Segment::new(format!("{}", o.value), o.label.clone())),
                );
                if let Some(o) = options.iter().find(|o| o.selected) {
                    control = control.selected(format!("{}", o.value));
                }
                let control = control.on_change(move |value, window, cx| {
                    if let Ok(value) = value.parse::<f64>() {
                        dispatch(Command::SetParam { key, value }, window, cx);
                    }
                });
                let mut head = div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(Text::new(TextStyle::Label, label.clone()));
                if *modified {
                    head = head.child(Text::new(TextStyle::Caption, "Changed").tone(Tone::Accent));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(head)
                    .child(control)
                    .child(Text::new(TextStyle::Caption, help.clone()).tone(Tone::Muted))
                    .into_any_element()
            }
        }
    }
}
