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
    ChoiceGroupView, Command, FusionChoice, MethodView, ParameterKey, ParameterView, SegmentView,
    TransformChoice,
};
use std::fmt::Debug;
use ui_kit::theme::Tone;
use ui_kit::{
    Button, ButtonSize, ButtonVariant, Card, ChoiceCardGroup, ChoiceOption, Divider, IconName,
    RadioCardGroup, Segment, SegmentedControl, SliderField, Text, TextStyle,
};

/// The Method step. A view the wizard holds and feeds with `set_view`. IDs:
/// `method-step`, `reset-defaults`, the groups `alignment` and `fusion`
/// (options `(group, "<Key>")`), the sliders `param-<name>` and the segmented
/// control `param-activity-window`.
pub struct MethodStep {
    view: Option<MethodView>,
    sliders: Vec<(ParameterKey, Entity<SliderState>)>,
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
        for parameter in &view.parameters {
            self.adjust_slider(parameter, window, cx);
        }
        if self.view.as_ref() != Some(view) {
            self.view = Some(view.clone());
            cx.notify();
        }
    }

    /// Moves the slider of `parameter` to the core's value, creating it the first time.
    fn adjust_slider(
        &mut self,
        parameter: &ParameterView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ParameterView::Slider {
            key,
            value,
            minimum,
            maximum,
            step,
            ..
        } = parameter
        else {
            return;
        };
        match self
            .sliders
            .iter()
            .find(|(slider_key, _)| slider_key == key)
        {
            Some((_, state)) => {
                let current = match state.read(cx).value() {
                    SliderValue::Single(value_as_float) => value_as_float,
                    SliderValue::Range(_, end) => end,
                };
                if (f64::from(current) - value).abs() > 1e-6 {
                    let value_as_float = *value as f32;
                    state.update(cx, |slider, cx| {
                        slider.set_value(value_as_float, window, cx)
                    });
                }
            }
            None => {
                let state = cx.new(|_| {
                    SliderState::new()
                        .min(*minimum as f32)
                        .max(*maximum as f32)
                        .step(*step as f32)
                        .default_value(*value as f32)
                });
                self.follow_slider(&state, *key, window, cx);
                self.sliders.push((*key, state));
            }
        }
    }

    /// Dispatches `SetParameter` for `key` whenever the slider `state` changes.
    fn follow_slider(
        &mut self,
        state: &Entity<SliderState>,
        key: ParameterKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dispatch = self.dispatch.clone();
        self.subscriptions.push(cx.subscribe_in(
            state,
            window,
            move |_: &mut Self, _, event: &SliderEvent, window, cx| {
                if let SliderEvent::Change(value) = event {
                    let value = match value {
                        SliderValue::Single(value) => *value,
                        SliderValue::Range(_, end) => *end,
                    };
                    dispatch(
                        Command::SetParameter {
                            key,
                            value: f64::from(value),
                        },
                        window,
                        cx,
                    );
                }
            },
        ));
    }

    /// The element ID of a parameter's control.
    fn parameter_id(key: ParameterKey) -> &'static str {
        match key {
            ParameterKey::SmoothingRadius => "param-smoothing-radius",
            ParameterKey::TransitionWidth => "param-transition-width",
            ParameterKey::PyramidLevels => "param-pyramid-levels",
            ParameterKey::ActivityWindow => "param-activity-window",
        }
    }

    /// The card options of `group`.
    fn options<K: Debug>(group: &ChoiceGroupView<K>) -> Vec<ChoiceOption> {
        group
            .options
            .iter()
            .map(|choice| {
                let option = ChoiceOption::new(
                    format!("{:?}", choice.key),
                    choice.label.clone(),
                    choice.description.clone(),
                );
                match &choice.default_label {
                    Some(word) => option.default_label(word.clone()),
                    None => option,
                }
            })
            .collect()
    }

    /// The key of the selected option of `group`.
    fn chosen<K: Debug>(group: &ChoiceGroupView<K>) -> Option<SharedString> {
        group
            .options
            .iter()
            .find(|choice| choice.selected)
            .map(|choice| format!("{:?}", choice.key).into())
    }

    /// The option of `group` whose key is written `value`.
    fn pick<K: Debug + Clone>(group: &ChoiceGroupView<K>, value: &str) -> Option<K> {
        group
            .options
            .iter()
            .find(|choice| format!("{:?}", choice.key) == value)
            .map(|choice| choice.key.clone())
    }

    /// A titled section over `choices`.
    fn section(title: &str, description: &str, choices: impl IntoElement) -> gpui_kit::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(Text::new(TextStyle::Section, title.to_owned()))
            .child(Text::new(TextStyle::Caption, description.to_owned()).tone(Tone::Muted))
            .child(choices)
    }

    /// The intro line with the Reset button.
    fn heading_line(view: &MethodView, dispatch: &Dispatch) -> gpui_kit::Div {
        let reset = {
            let dispatch = dispatch.clone();
            Button::new("reset-defaults", view.reset.label.clone())
                .icon(IconName::Reset)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .disabled(!view.reset.enabled)
                .on_click(move |_, window, cx| dispatch(Command::ResetParameters, window, cx))
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(Text::new(TextStyle::Body, view.introduction.clone()).tone(Tone::Muted))
            .child(reset)
    }

    /// The Alignment card.
    fn alignment_card(view: &MethodView, dispatch: &Dispatch) -> Card {
        let (group, dispatch) = (view.alignment.clone(), dispatch.clone());
        let choices = RadioCardGroup::new("alignment")
            .options(Self::options(&group))
            .on_change(move |value, window, cx| {
                if let Some(choice) = Self::pick::<TransformChoice>(&group, value) {
                    dispatch(Command::SetTransform(choice), window, cx);
                }
            });
        let choices = match Self::chosen(&view.alignment) {
            Some(value) => choices.selected(value),
            None => choices,
        };
        Card::new("alignment-card").child(Self::section(
            &view.alignment.title,
            &view.alignment.description,
            choices,
        ))
    }

    /// The Fusion card with the parameters of the chosen fusion.
    fn fusion_card(&self, view: &MethodView, dispatch: &Dispatch) -> Card {
        let (group, dispatch) = (view.fusion.clone(), dispatch.clone());
        let choices = ChoiceCardGroup::new("fusion")
            .options(Self::options(&group))
            .on_change(move |value, window, cx| {
                if let Some(choice) = Self::pick::<FusionChoice>(&group, value) {
                    dispatch(Command::SetFusion(choice), window, cx);
                }
            });
        let choices = match Self::chosen(&view.fusion) {
            Some(value) => choices.selected(value),
            None => choices,
        };
        let mut body = Self::section(&view.fusion.title, &view.fusion.description, choices)
            .child(Divider::horizontal());
        for parameter in &view.parameters {
            body = body.child(self.parameter_control(parameter));
        }
        Card::new("fusion-card").child(body)
    }

    /// The control of `parameter`.
    fn parameter_control(&self, parameter: &ParameterView) -> gpui_kit::AnyElement {
        match parameter {
            ParameterView::Slider {
                key,
                label,
                value_text,
                minimum_text,
                maximum_text,
                help,
                modified,
                ..
            } => match self
                .sliders
                .iter()
                .find(|(slider_key, _)| slider_key == key)
            {
                Some((_, state)) => SliderField::new(
                    Self::parameter_id(*key),
                    state,
                    label.clone(),
                    value_text.clone(),
                )
                .range(minimum_text.clone(), maximum_text.clone())
                .help(help.clone())
                .modified(*modified)
                .into_any_element(),
                None => div().into_any_element(),
            },
            ParameterView::Segmented {
                key,
                label,
                options,
                help,
                modified,
            } => self.segmented(*key, label, options, help, *modified),
        }
    }

    /// The segmented control of a parameter, with its label, change mark and help.
    fn segmented(
        &self,
        key: ParameterKey,
        label: &str,
        options: &[SegmentView],
        help: &str,
        modified: bool,
    ) -> gpui_kit::AnyElement {
        let dispatch = self.dispatch.clone();
        let mut control = SegmentedControl::new(Self::parameter_id(key)).options(
            options
                .iter()
                .map(|segment| Segment::new(format!("{}", segment.value), segment.label.clone())),
        );
        if let Some(segment) = options.iter().find(|segment| segment.selected) {
            control = control.selected(format!("{}", segment.value));
        }
        let control = control.on_change(move |value, window, cx| {
            if let Ok(value) = value.parse::<f64>() {
                dispatch(Command::SetParameter { key, value }, window, cx);
            }
        });
        let mut head = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(Text::new(TextStyle::Label, label.to_owned()));
        if modified {
            head = head.child(Text::new(TextStyle::Caption, "Changed").tone(Tone::Accent));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(head)
            .child(control)
            .child(Text::new(TextStyle::Caption, help.to_owned()).tone(Tone::Muted))
            .into_any_element()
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
        step.child(Self::heading_line(view, &dispatch))
            .child(Self::alignment_card(view, &dispatch))
            .child(self.fusion_card(view, &dispatch))
    }
}
