//! `SegmentedControl`: an exclusive choice among two to four options.

use std::rc::Rc;

use gpui_kit::base::{Radio, RadioGroup};
use gpui_kit::{
    App, Axis, ElementId, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, px,
};

use crate::theme::{MONO_FAMILY, Tokens};

/// The callback of a segmented control: it receives the value of the chosen segment.
type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// One option of a [`SegmentedControl`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    /// The value the control reports when this option is chosen.
    pub value: SharedString,
    /// The text on the segment; also its accessibility label.
    pub label: SharedString,
}

impl Segment {
    /// An option with a value and its label.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// An exclusive choice drawn as joined 28 px segments on a sunken track.
///
/// Props: element ID, the options (label and value), the selected value,
/// mono labels, disabled and a change handler. A click on the selected
/// segment emits nothing; a disabled control never emits. Each segment has the
/// ID `(id, value)` and reports `checked` and its label.
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    options: Vec<Segment>,
    selected: Option<SharedString>,
    mono: bool,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl SegmentedControl {
    /// A control with no options yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: Vec::new(),
            selected: None,
            mono: false,
            disabled: false,
            on_change: None,
        }
    }

    /// Adds an option.
    pub fn option(mut self, segment: Segment) -> Self {
        self.options.push(segment);
        self
    }

    /// Sets the options.
    pub fn options(mut self, segments: impl IntoIterator<Item = Segment>) -> Self {
        self.options.extend(segments);
        self
    }

    /// Marks the option with this value as selected.
    pub fn selected(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// Draws the labels in the mono face.
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// Disables the control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Calls `handler` with the value of a newly chosen option.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let size = self.options.len();
        let id = self.id.clone();
        let segments = self.options.into_iter().enumerate().map(|(index, option)| {
            let on = self.selected.as_ref() == Some(&option.value);
            let mut radio = Radio::new((id.clone(), option.value.clone()))
                .checked(on)
                .disabled(self.disabled)
                .accessibility_label(option.label.clone())
                .set_position(index + 1, size)
                .flex_1()
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(tokens.radius.small)
                .bg(if on {
                    palette.hover
                } else {
                    gpui_kit::hsla(0.0, 0.0, 0.0, 0.0)
                })
                .text_color(if on {
                    palette.text
                } else {
                    palette.text_secondary
                })
                .text_size(px(12.0))
                .font_weight(if on {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .child(option.label);
            if self.mono {
                radio = radio.font_family(MONO_FAMILY);
            }
            if let Some(handler) = self.on_change.clone() {
                let value = option.value;
                radio = radio.on_change(move |_, _, window, cx| handler(&value, window, cx));
            }
            radio
        });
        RadioGroup::new(self.id)
            .axis(Axis::Horizontal)
            .flex()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(tokens.radius.medium)
            .bg(palette.sunken)
            .border_1()
            .border_color(palette.line_soft)
            .children(segments)
    }
}
