//! `Modal` and `Dialog`: the overlay surface with chrome and the confirm dialog.

use std::rc::Rc;

use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, Div, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, Size, Stateful,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};

use crate::components::{Button, ButtonVariant, Text};
use crate::icon::{Icon, IconName};
use crate::theme::{Palette, Tokens, Tone};

/// The gap a modal keeps to each window edge.
pub const MODAL_MARGIN: f32 = 24.0;
/// The header's height.
pub const MODAL_HEADER_HEIGHT: f32 = 72.0;
/// The footer's height.
pub const MODAL_FOOTER_HEIGHT: f32 = 68.0;

/// An overlay surface: a scrim over the whole window and a centred panel with
/// an optional 72 px header, a body and an optional 68 px footer.
///
/// Props: element ID, an accessibility label, width (1040 px) and height
/// (720 px; `None` fits the content), corner radius (16 px), `raised` (the
/// dialog's surface instead of the panel's) and the header, body and footer
/// slots. The panel shrinks to the window minus 24 px on each side. The
/// owner closes it by no longer drawing it. IDs: the scrim is `id`, the panel
/// `(id, "panel")`, the slots `(id, "header")`, `(id, "body")` and
/// `(id, "footer")`.
#[derive(IntoElement)]
pub struct Modal {
    id: ElementId,
    label: Option<SharedString>,
    width: Pixels,
    height: Option<Pixels>,
    radius: Option<Pixels>,
    raised: bool,
    header: Option<AnyElement>,
    body: Option<AnyElement>,
    footer: Option<AnyElement>,
}

impl Modal {
    /// A 1040 × 720 modal with empty slots.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            width: px(1040.0),
            height: Some(px(720.0)),
            radius: None,
            raised: false,
            header: None,
            body: None,
            footer: None,
        }
    }

    /// Names the modal for the accessibility tree.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the wanted width and height; `None` height fits the content.
    pub fn size(mut self, width: Pixels, height: Option<Pixels>) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Sets the corner radius.
    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = Some(radius);
        self
    }

    /// Draws the raised surface of a dialog.
    pub fn raised(mut self, raised: bool) -> Self {
        self.raised = raised;
        self
    }

    /// Sets the header content.
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Sets the body content.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// Sets the footer content.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// The size a modal of `wanted` takes in a window of `available`: it shrinks
    /// to the window minus 24 px on each side and never grows past `wanted`.
    pub fn fit(wanted: Pixels, available: Pixels) -> Pixels {
        wanted.min((available - px(2.0 * MODAL_MARGIN)).max(px(0.0)))
    }
}

impl Modal {
    /// The ID of the part `name` of this modal.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The panel with its surface, border and shadow, sized to fit the window.
    fn panel_frame(
        &self,
        viewport: Size<Pixels>,
        palette: &Palette,
        tokens: &Tokens,
    ) -> ObservedElement<Stateful<Div>> {
        let radius = self.radius.unwrap_or(tokens.radius.modal);
        let panel = div()
            .id(self.part("panel"))
            .test_support()
            .flex()
            .flex_col()
            .overflow_hidden()
            .w(Modal::fit(self.width, viewport.width))
            .rounded(radius)
            .border_1()
            .border_color(palette.line)
            .bg(if self.raised {
                palette.raised
            } else {
                palette.panel
            })
            .shadow(tokens.elevation.modal.clone())
            .text_color(palette.text);
        match self.height {
            Some(height) => panel.h(Modal::fit(height, viewport.height)),
            None => panel.max_h(Modal::fit(px(f32::MAX / 4.0), viewport.height)),
        }
    }

    /// The header strip around `content`.
    fn header_strip(
        &self,
        content: AnyElement,
        palette: &Palette,
    ) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part("header"))
            .test_support()
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(MODAL_HEADER_HEIGHT))
            .pl(px(24.0))
            .pr(px(16.0))
            .border_b_1()
            .border_color(palette.line)
            .child(content)
    }

    /// The body area around `content`; it takes the window colour when the modal has chrome.
    fn body_area(
        &self,
        content: AnyElement,
        chrome: bool,
        palette: &Palette,
    ) -> ObservedElement<Stateful<Div>> {
        let body = div()
            .id(self.part("body"))
            .test_support()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(content);
        if chrome {
            body.bg(palette.background)
        } else {
            body
        }
    }

    /// The footer strip around `content`.
    fn footer_strip(
        &self,
        content: AnyElement,
        palette: &Palette,
    ) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part("footer"))
            .test_support()
            .flex()
            .items_center()
            .flex_shrink_0()
            .h(px(MODAL_FOOTER_HEIGHT))
            .pl(px(24.0))
            .pr(px(20.0))
            .border_t_1()
            .border_color(palette.line)
            .bg(palette.panel)
            .child(content)
    }
}

impl RenderOnce for Modal {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let chrome = self.header.is_some() || self.footer.is_some();
        let header = self.header.take();
        let body = self.body.take();
        let footer = self.footer.take();
        let panel = self
            .panel_frame(window.viewport_size(), &palette, tokens)
            .children(header.map(|content| self.header_strip(content, &palette)))
            .children(body.map(|content| self.body_area(content, chrome, &palette)))
            .children(footer.map(|content| self.footer_strip(content, &palette)));
        let scrim = div()
            .id(self.id.clone())
            .test_support()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .bg(palette.scrim)
            .child(panel);
        match self.label {
            Some(label) => scrim.aria_label(label),
            None => scrim,
        }
    }
}

/// The callback of a modal button.
type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A two-choice confirmation on a small [`Modal`] (452 px, radius 14).
///
/// Props: element ID, title and body, an icon and its tone (a warning
/// triangle by default), the cancel and confirm labels, `destructive` (the
/// confirm button is danger instead of primary) and the two handlers. Escape
/// acts as Cancel while the keyboard is inside the dialog; the owner gives it
/// to Cancel on open through `cancel_handle`. IDs: `(id, "cancel")` and
/// `(id, "confirm")`.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    body: SharedString,
    icon: IconName,
    tone: Tone,
    cancel_label: SharedString,
    confirm_label: SharedString,
    destructive: bool,
    cancel_handle: Option<FocusHandle>,
    on_cancel: Option<Handler>,
    on_confirm: Option<Handler>,
}

impl Dialog {
    /// A dialog with "Cancel" and "Confirm" buttons.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: body.into(),
            icon: IconName::AlertTriangle,
            tone: Tone::Warning,
            cancel_label: "Cancel".into(),
            confirm_label: "Confirm".into(),
            destructive: false,
            cancel_handle: None,
            on_cancel: None,
            on_confirm: None,
        }
    }

    /// Sets the icon and the tone of its tile.
    pub fn icon(mut self, icon: IconName, tone: Tone) -> Self {
        self.icon = icon;
        self.tone = tone;
        self
    }

    /// Sets the two button labels.
    pub fn labels(
        mut self,
        cancel: impl Into<SharedString>,
        confirm: impl Into<SharedString>,
    ) -> Self {
        self.cancel_label = cancel.into();
        self.confirm_label = confirm.into();
        self
    }

    /// Draws the confirm button as a danger button.
    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    /// Lets the owner give the keyboard to Cancel when it opens the dialog.
    pub fn cancel_handle(mut self, handle: &FocusHandle) -> Self {
        self.cancel_handle = Some(handle.clone());
        self
    }

    /// Called on Cancel and on Escape.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Called on Confirm.
    pub fn on_confirm(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }
}

impl Dialog {
    /// The ID of the part `name` of this dialog.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The Cancel button; it takes the owner's keyboard handle when there is one.
    fn cancel_button(&self) -> Button {
        let on_cancel = self.on_cancel.clone();
        let button = Button::new(self.part("cancel"), self.cancel_label.clone());
        let button = match &self.cancel_handle {
            Some(handle) => button.track_focus(handle),
            None => button,
        };
        button.on_click(move |_, window, cx| {
            if let Some(handler) = &on_cancel {
                handler(window, cx);
            }
        })
    }

    /// The Confirm button; it is a danger button when the dialog is destructive.
    fn confirm_button(&self) -> Button {
        let on_confirm = self.on_confirm.clone();
        Button::new(self.part("confirm"), self.confirm_label.clone())
            .variant(if self.destructive {
                ButtonVariant::Danger
            } else {
                ButtonVariant::Primary
            })
            .on_click(move |_, window, cx| {
                if let Some(handler) = &on_confirm {
                    handler(window, cx);
                }
            })
    }

    /// The tone's icon tile beside the title and the body text.
    fn message_row(&self, palette: &Palette) -> Div {
        let (soft, icon_color) = (palette.soft_tone(self.tone), palette.tone(self.tone));
        div()
            .flex()
            .items_start()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .size(px(36.0))
                    .rounded(px(18.0))
                    .bg(soft)
                    .child(Icon::new(self.icon).size(px(18.0)).color(icon_color)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(Text::dialog_title(self.title.clone()))
                    .child(Text::body(self.body.clone()).tone(Tone::Muted)),
            )
    }

    /// The modal's content: the message row over the two buttons.
    fn content(&self, palette: &Palette) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .p(px(22.0))
            .pb(px(18.0))
            .child(self.message_row(palette))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(self.cancel_button())
                    .child(self.confirm_button()),
            )
    }
}

impl RenderOnce for Dialog {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let dialog_radius = Tokens::active(cx).radius.dialog;
        let content = self.content(&palette);
        let on_cancel = self.on_cancel;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(handler) = &on_cancel
                {
                    handler(window, cx);
                }
            })
            .child(
                Modal::new(self.id)
                    .label(self.title)
                    .size(px(452.0), None)
                    .radius(dialog_radius)
                    .raised(true)
                    .body(content),
            )
    }
}
