//! `Slider` and `SliderField`: a continuous value, bare or with its label,
//! value tag, modified dot, range captions and help.

use gpui_kit::component::slider::{Slider as BaseSlider, SliderState};
use gpui_kit::{
    App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window, div, px,
};

use crate::components::{Text, TextStyle};
use crate::theme::{Tokens, Tone};

/// A slider over a [`SliderState`]: a 4 px track, an accent fill and a 16 px
/// white thumb.
///
/// The state owns the range, the step and the value; read the value from it
/// or subscribe to its `SliderEvent`s. A disabled slider ignores the pointer
/// and the keyboard.
#[derive(IntoElement)]
pub struct Slider {
    state: Entity<SliderState>,
    label: SharedString,
    disabled: bool,
}

impl Slider {
    /// A slider named `label` for the accessibility tree.
    pub fn new(state: &Entity<SliderState>, label: impl Into<SharedString>) -> Self {
        Self {
            state: state.clone(),
            label: label.into(),
            disabled: false,
        }
    }

    /// Disables the slider.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        BaseSlider::new(&self.state)
            .accessibility_label(self.label)
            .disabled(self.disabled)
    }
}

/// A labelled slider.
///
/// Props: element ID, the slider state, the label, the value text (shown in a
/// mono tag), `modified` (a dot beside the label while the value differs
/// from its default), the captions under both ends of the track, a help text
/// and disabled. Its parts have IDs `(id, "label")`, `(id, "value")`,
/// `(id, "modified")`, `(id, "min")`, `(id, "max")` and `(id, "help")`, and
/// report their text as accessibility labels.
#[derive(IntoElement)]
pub struct SliderField {
    id: ElementId,
    state: Entity<SliderState>,
    label: SharedString,
    value_text: SharedString,
    modified: bool,
    min_text: Option<SharedString>,
    max_text: Option<SharedString>,
    help: Option<SharedString>,
    disabled: bool,
}

impl SliderField {
    /// A field for `state` with its label and the text of its current value.
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<SliderState>,
        label: impl Into<SharedString>,
        value_text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: label.into(),
            value_text: value_text.into(),
            modified: false,
            min_text: None,
            max_text: None,
            help: None,
            disabled: false,
        }
    }

    /// Shows the "changed from default" dot beside the label.
    pub fn modified(mut self, modified: bool) -> Self {
        self.modified = modified;
        self
    }

    /// Sets the captions under the two ends of the track.
    pub fn range(mut self, min: impl Into<SharedString>, max: impl Into<SharedString>) -> Self {
        self.min_text = Some(min.into());
        self.max_text = Some(max.into());
        self
    }

    /// Sets the help text under the track.
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Disables the slider.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SliderField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let p = tokens.palette;
        let mono = tokens.text.mono;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };

        let dot = self.modified.then(|| {
            div()
                .id(part("modified"))
                .test_support()
                .aria_label("Changed from default")
                .size(px(6.0))
                .rounded(px(3.0))
                .bg(p.accent)
        });
        let value = div()
            .id(part("value"))
            .test_support()
            .aria_label(self.value_text.clone())
            .px(px(8.0))
            .py(px(4.0))
            .rounded(tokens.radius.sm)
            .bg(p.hover)
            .text_color(p.text)
            .text_size(px(12.0))
            .font_family(mono.family())
            .font_weight(FontWeight::MEDIUM)
            .child(self.value_text);
        let ends = self.min_text.zip(self.max_text).map(|(min, max)| {
            div()
                .flex()
                .justify_between()
                .child(Text::mono(min).tone(Tone::Muted).id(part("min")))
                .child(Text::mono(max).tone(Tone::Muted).id(part("max")))
        });

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                Text::new(TextStyle::Label, self.label.clone()).id(part("label")),
                            )
                            .children(dot),
                    )
                    .child(value),
            )
            .child(Slider::new(&self.state, self.label).disabled(self.disabled))
            .children(ends)
            .children(self.help.map(|help| {
                Text::new(TextStyle::Label, help)
                    .tone(Tone::Muted)
                    .id(part("help"))
            }))
    }
}
