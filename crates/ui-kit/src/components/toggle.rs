//! `Checkbox` and `Switch`: the binary controls of the design's "Controls".
//!
//! Both sit on gpui-base's unstyled controls, which own the click, keyboard
//! and accessibility behaviour; the geometry and colours are the design's.

use std::rc::Rc;

use gpui_kit::base::{CheckboxState, Switch as BaseSwitch};
use gpui_kit::{
    App, ClickEvent, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};

use crate::components::{Text, TextStyle};
use crate::icon::{Icon, IconName};
use crate::theme::{Tokens, Tone};

/// How much of a disabled checkbox stays visible.
pub const CHECKBOX_DISABLED_OPACITY: f32 = 0.35;
/// How much of a disabled switch stays visible.
pub const SWITCH_DISABLED_OPACITY: f32 = 0.40;

/// The callback of a switch or check box: it receives the next on or off value.
type ToggleHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A binary choice drawn as an 18 px box.
///
/// Props: element ID, checked, an optional visible label (also the
/// accessibility label), disabled (drawn at 35%) and a handler that receives
/// the next value. A disabled checkbox never calls it.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    disabled: bool,
    on_change: Option<ToggleHandler>,
}

impl Checkbox {
    /// An unchecked checkbox.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            label: None,
            accessibility_label: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Names the control for the accessibility tree without drawing a label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the checked state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Shows a label beside the box and names the control with it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Disables the checkbox.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Calls `handler` with the next value when the user toggles the box.
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let radius = Tokens::active(cx).radius.extra_small;
        let state = if self.checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let mark = if self.checked {
            div()
                .size(px(18.0))
                .rounded(radius)
                .bg(palette.accent_fill)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::Check)
                        .size(px(12.0))
                        .color(palette.on_fill),
                )
        } else {
            div()
                .size(px(18.0))
                .rounded(radius)
                .border_1()
                .border_color(palette.text_tertiary)
        };
        let mut root = gpui_kit::base::Checkbox::new(self.id)
            .state(state)
            .disabled(self.disabled)
            .h(px(18.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(mark.flex_shrink_0());
        if let Some(name) = self.accessibility_label {
            root = root.accessibility_label(name);
        }
        if let Some(label) = self.label {
            root = root
                .accessibility_label(label.clone())
                .child(Text::new(TextStyle::Label, label).tone(Tone::Muted));
        }
        if self.disabled {
            root = root.opacity(CHECKBOX_DISABLED_OPACITY);
        }
        if let Some(handler) = self.on_change.filter(|_| !self.disabled) {
            root = root.on_change(move |next, event, window, cx| {
                handler(next == CheckboxState::Checked, event, window, cx)
            });
        }
        root
    }
}

/// An on/off toggle drawn as a 32 × 18 track with a 14 px thumbnail.
///
/// Props: element ID, checked, an optional visible label (also the
/// accessibility label), disabled (drawn at 40%) and a handler that receives
/// the next value. A disabled switch never calls it.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    disabled: bool,
    on_change: Option<ToggleHandler>,
}

impl Switch {
    /// An off switch.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            label: None,
            accessibility_label: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the on state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Shows a label beside the track and names the control with it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Names the control for the accessibility tree without drawing a label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Disables the switch.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Calls `handler` with the next value when the user toggles the switch.
    pub fn on_change(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let track = div()
            .relative()
            .flex_shrink_0()
            .w(px(32.0))
            .h(px(18.0))
            .rounded(px(9.0))
            .bg(if self.checked {
                palette.accent_fill
            } else {
                palette.track_off
            })
            .child(
                div()
                    .absolute()
                    .top(px(2.0))
                    .left(px(if self.checked { 16.0 } else { 2.0 }))
                    .size(px(14.0))
                    .rounded(px(7.0))
                    .bg(palette.on_fill),
            );
        let name = self.accessibility_label.or_else(|| self.label.clone());
        let mut root = BaseSwitch::new(self.id)
            .checked(self.checked)
            .disabled(self.disabled)
            .h(px(18.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(track);
        if let Some(name) = name {
            root = root.accessibility_label(name);
        }
        if let Some(label) = self.label {
            root = root.child(Text::new(TextStyle::Label, label).tone(Tone::Muted));
        }
        if self.disabled {
            root = root.opacity(SWITCH_DISABLED_OPACITY);
        }
        if let Some(handler) = self.on_change.filter(|_| !self.disabled) {
            root = root.on_change(move |next, event, window, cx| handler(next, event, window, cx));
        }
        root
    }
}
