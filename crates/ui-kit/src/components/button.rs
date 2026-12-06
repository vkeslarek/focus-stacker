//! `Button` and `IconButton`: the command buttons of the design's "Controls".

use std::rc::Rc;

use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::Button as BaseButton;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FocusHandle, FontWeight, Hsla, IntoElement, ParentElement as _,
    Pixels, RenderOnce, SharedString, Styled as _, Window, div, hsla, px, relative,
};

use crate::icon::{Icon, IconName};
use crate::theme::{Palette, Tokens};

/// How a button looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The accent-filled main action.
    Primary,
    /// A raised button with a line.
    Secondary,
    /// A transparent button.
    Ghost,
    /// The destructive filled action.
    Danger,
    /// Transparent with danger-coloured text.
    DangerText,
}

/// The height steps of a button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    /// 28 px.
    Small,
    /// 32 px.
    #[default]
    Medium,
    /// 34 px.
    Large,
}

impl ButtonSize {
    /// The button's height.
    pub fn height(self) -> Pixels {
        match self {
            ButtonSize::Small => px(28.0),
            ButtonSize::Medium => px(32.0),
            ButtonSize::Large => px(34.0),
        }
    }
}

/// The fill, line and text colours of a button state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonColors {
    /// Fill.
    pub background: Hsla,
    /// Border.
    pub border: Hsla,
    /// Label and icon.
    pub foreground: Hsla,
}

impl ButtonVariant {
    /// The resting colours of this variant, or the disabled colours.
    pub fn colors(self, palette: &Palette, disabled: bool) -> ButtonColors {
        let clear = hsla(0.0, 0.0, 0.0, 0.0);
        if disabled {
            return ButtonColors {
                background: palette.hover,
                border: palette.line,
                foreground: palette.text_tertiary,
            };
        }
        match self {
            ButtonVariant::Primary => ButtonColors {
                background: palette.accent_fill,
                border: clear,
                foreground: palette.on_fill,
            },
            ButtonVariant::Secondary => ButtonColors {
                background: palette.raised,
                border: palette.line,
                foreground: palette.text,
            },
            ButtonVariant::Ghost => ButtonColors {
                background: clear,
                border: clear,
                foreground: palette.text_secondary,
            },
            ButtonVariant::Danger => ButtonColors {
                background: palette.danger_fill,
                border: clear,
                foreground: palette.on_fill,
            },
            ButtonVariant::DangerText => ButtonColors {
                background: clear,
                border: clear,
                foreground: palette.danger,
            },
        }
    }

    /// The font weight of the label: semibold for the filled variants, medium for the others.
    fn weight(self) -> FontWeight {
        match self {
            ButtonVariant::Primary | ButtonVariant::Danger => FontWeight::SEMIBOLD,
            _ => FontWeight::MEDIUM,
        }
    }

    /// The horizontal padding of a button of this variant at `size`.
    fn padding(self, size: ButtonSize) -> Pixels {
        match (size, self) {
            (ButtonSize::Small, ButtonVariant::Ghost | ButtonVariant::DangerText) => px(8.0),
            (ButtonSize::Small, _) => px(10.0),
            (ButtonSize::Medium, ButtonVariant::Primary | ButtonVariant::Danger) => px(14.0),
            (ButtonSize::Medium, _) => px(12.0),
            (ButtonSize::Large, _) => px(16.0),
        }
    }
}

/// The callback of a button click.
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A command button.
///
/// Props: element ID, label, variant, size, leading icon, count badge, a
/// progress fraction drawn as a 2 px line on the bottom edge, loading,
/// disabled, tooltip and click handler. A disabled or loading button reports
/// `disabled` and never calls its handler.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    size: ButtonSize,
    icon: Option<IconName>,
    badge: Option<usize>,
    progress: Option<f32>,
    loading: bool,
    disabled: bool,
    tooltip: Option<SharedString>,
    handle: Option<FocusHandle>,
    on_click: Option<ClickHandler>,
}

impl Button {
    /// A secondary button of medium size.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::Secondary,
            size: ButtonSize::Medium,
            icon: None,
            badge: None,
            progress: None,
            loading: false,
            disabled: false,
            tooltip: None,
            handle: None,
            on_click: None,
        }
    }

    /// Uses a caller-owned input handle, so the caller can give the button the keyboard.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Sets the variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Draws an icon before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Draws a count pill after the label.
    pub fn badge(mut self, count: usize) -> Self {
        self.badge = Some(count);
        self
    }

    /// Draws a 2 px progress line on the bottom edge; `fraction` is `0.0..=1.0`.
    pub fn progress(mut self, fraction: f32) -> Self {
        self.progress = Some(fraction.clamp(0.0, 1.0));
        self
    }

    /// Shows a spinner and ignores clicks while `loading`.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Disables the button.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows a tooltip on hover.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Sets the click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The badge pill of a button: 18 px, translucent white on a filled button.
    fn count_pill(count: usize, text: Hsla, filled: bool, palette: &Palette) -> impl IntoElement {
        let fill = if filled {
            hsla(0.0, 0.0, 1.0, 0.22)
        } else {
            palette.hover
        };
        div()
            .min_w(px(18.0))
            .h(px(18.0))
            .px(px(5.0))
            .rounded(px(9.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(fill)
            .text_color(text)
            .text_size(px(11.0))
            .font_weight(if filled {
                FontWeight::BOLD
            } else {
                FontWeight::SEMIBOLD
            })
            .child(count.to_string())
    }

    /// Builds the themed base button with the shared geometry and colours.
    fn styled_base(
        id: ElementId,
        variant: ButtonVariant,
        size: ButtonSize,
        disabled: bool,
        cx: &App,
    ) -> BaseButton {
        let tokens = Tokens::active(cx);
        let colors = variant.colors(&tokens.palette, disabled);
        let radius = if size == ButtonSize::Small {
            px(7.0)
        } else {
            tokens.radius.medium
        };
        // The default variant carries the 1 px border the design draws.
        BaseButton::new(id)
            .disabled(disabled)
            .h(size.height())
            .rounded(radius)
            .bg(colors.background)
            .border_color(colors.border)
            .text_color(colors.foreground)
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.disabled;
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let colors = self.variant.colors(&palette, disabled);
        let filled = matches!(self.variant, ButtonVariant::Primary | ButtonVariant::Danger);
        let label = self.label.clone();

        let mut button = Button::styled_base(self.id, self.variant, self.size, disabled, cx)
            .px(self.variant.padding(self.size))
            .accessibility_label(label.clone());
        if let Some(text) = self.tooltip {
            button = button.tooltip(text);
        }
        if let Some(handle) = &self.handle {
            button = button.track_focus(handle);
        }
        if self.loading {
            button = button.loading(true);
        }
        if let Some(handler) = self.on_click.filter(|_| !disabled && !self.loading) {
            button = button.on_click(move |event, window, cx| handler(event, window, cx));
        }
        let text_size = if self.size == ButtonSize::Small {
            px(12.0)
        } else {
            tokens.text.body.size
        };
        button
            .when_some(self.icon, |button, name| {
                button.child(Icon::new(name).color(colors.foreground))
            })
            .child(
                div()
                    .text_size(text_size)
                    .font_weight(self.variant.weight())
                    .child(label),
            )
            .children(self.badge.map(|count| {
                Button::count_pill(count, colors.foreground, filled && !disabled, &palette)
            }))
            .children(self.progress.map(|fraction| {
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .h(px(2.0))
                    .w(relative(fraction))
                    .bg(palette.accent)
            }))
    }
}

/// A 32 × 32 icon-only button. Its label is required: it names the button for
/// the accessibility tree and is shown as the tooltip.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    /// An icon button with its accessibility label.
    pub fn new(id: impl Into<ElementId>, icon: IconName, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            disabled: false,
            on_click: None,
        }
    }

    /// Disables the button.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The colours of an icon button: a hover-grey well and secondary ink.
    pub fn colors(palette: &Palette, disabled: bool) -> ButtonColors {
        ButtonColors {
            background: palette.hover,
            border: if disabled {
                palette.line
            } else {
                hsla(0.0, 0.0, 0.0, 0.0)
            },
            foreground: if disabled {
                palette.text_tertiary
            } else {
                palette.text_secondary
            },
        }
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let colors = IconButton::colors(&tokens.palette, self.disabled);
        let mut button = Button::styled_base(
            self.id,
            ButtonVariant::Secondary,
            ButtonSize::Medium,
            self.disabled,
            cx,
        )
        .w(px(32.0))
        .p_0()
        .bg(colors.background)
        .border_color(colors.border)
        .text_color(colors.foreground)
        .accessibility_label(self.label.clone())
        .tooltip(self.label.clone());
        if let Some(handler) = self.on_click.filter(|_| !self.disabled) {
            button = button.on_click(move |event, window, cx| handler(event, window, cx));
        }
        button.child(Icon::new(self.icon).color(colors.foreground))
    }
}
