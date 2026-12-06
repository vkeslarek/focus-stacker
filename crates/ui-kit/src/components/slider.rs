//! `Slider` and `SliderField`: a continuous value, bare or with its label,
//! value tag, modified dot, range captions and help.

use gpui_kit::base::ObservedElement;
use gpui_kit::component::slider::{Slider as BaseSlider, SliderState};
use gpui_kit::{
    App, Div, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};

use crate::components::{Text, TextStyle};
use crate::theme::{Palette, Tokens, Tone};

/// A slider over a [`SliderState`]: a 4 px track, an accent fill and a 16 px
/// white thumbnail.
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
    minimum_text: Option<SharedString>,
    maximum_text: Option<SharedString>,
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
            minimum_text: None,
            maximum_text: None,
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
    pub fn range(
        mut self,
        minimum: impl Into<SharedString>,
        maximum: impl Into<SharedString>,
    ) -> Self {
        self.minimum_text = Some(minimum.into());
        self.maximum_text = Some(maximum.into());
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

impl SliderField {
    /// The ID of the part `name` of this field.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The small dot that marks a value changed from its default, if it is.
    fn modified_dot(&self, palette: &Palette) -> Option<ObservedElement<Stateful<Div>>> {
        self.modified.then(|| {
            div()
                .id(self.part("modified"))
                .test_support()
                .aria_label("Changed from default")
                .size(px(6.0))
                .rounded(px(3.0))
                .bg(palette.accent)
        })
    }

    /// The chip that shows the current value in the mono face.
    fn value_chip(&self, palette: &Palette, tokens: &Tokens) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part("value"))
            .test_support()
            .aria_label(self.value_text.clone())
            .px(px(8.0))
            .py(px(4.0))
            .rounded(tokens.radius.small)
            .bg(palette.hover)
            .text_color(palette.text)
            .text_size(px(12.0))
            .font_family(tokens.text.mono.family())
            .font_weight(FontWeight::MEDIUM)
            .child(self.value_text.clone())
    }

    /// The label with its dot on the left and the value chip on the right.
    fn header_row(&self, palette: &Palette, tokens: &Tokens) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(Text::new(TextStyle::Label, self.label.clone()).id(self.part("label")))
                    .children(self.modified_dot(palette)),
            )
            .child(self.value_chip(palette, tokens))
    }

    /// The minimum and maximum texts under the slider, when both are set.
    fn range_ends(&self) -> Option<Div> {
        self.minimum_text
            .clone()
            .zip(self.maximum_text.clone())
            .map(|(minimum, maximum)| {
                div()
                    .flex()
                    .justify_between()
                    .child(Text::mono(minimum).tone(Tone::Muted).id(self.part("min")))
                    .child(Text::mono(maximum).tone(Tone::Muted).id(self.part("max")))
            })
    }
}

impl RenderOnce for SliderField {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.header_row(&palette, tokens))
            .child(Slider::new(&self.state, self.label.clone()).disabled(self.disabled))
            .children(self.range_ends())
            .children(self.help.clone().map(|help| {
                Text::new(TextStyle::Label, help)
                    .tone(Tone::Muted)
                    .id(self.part("help"))
            }))
    }
}
