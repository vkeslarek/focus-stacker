//! `Tooltip`: the inverted help bubble, one line of text or a title and a body.

use gpui_kit::{
    AnyView, App, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px, relative,
};

use crate::theme::Tokens;

/// Element ID of a tooltip's title.
pub const TOOLTIP_TITLE_ID: &str = "tooltip-title";
/// Element ID of a tooltip's body.
pub const TOOLTIP_BODY_ID: &str = "tooltip-body";

/// An inverted tooltip: a light bubble in the dark theme and a dark one in the
/// light theme, 12 px text, a semibold title and a floating shadow.
///
/// Build it with [`Tooltip::text`] or [`Tooltip::titled`] and hand the view to
/// an element's `tooltip` handler with [`Tooltip::build`]. The title and the
/// body have the IDs [`TOOLTIP_TITLE_ID`] and [`TOOLTIP_BODY_ID`] and report
/// their text as accessibility labels.
pub struct Tooltip {
    title: Option<SharedString>,
    body: SharedString,
}

impl Tooltip {
    /// A tooltip of one text.
    pub fn text(body: impl Into<SharedString>) -> Self {
        Self {
            title: None,
            body: body.into(),
        }
    }

    /// A tooltip with a semibold title above its body.
    pub fn titled(title: impl Into<SharedString>, body: impl Into<SharedString>) -> Self {
        Self {
            title: Some(title.into()),
            body: body.into(),
        }
    }

    /// The view to return from a `tooltip` handler.
    pub fn build(self, _: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let title = self.title.clone().map(|title| {
            div()
                .id(TOOLTIP_TITLE_ID)
                .test_support()
                .aria_label(title.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .mb(px(2.0))
                .child(title)
        });
        // The outer box keeps a gap between the bubble and the pointer.
        div().m(px(8.0)).child(
            div()
                .max_w(px(320.0))
                .px(px(12.0))
                .py(px(10.0))
                .rounded(tokens.radius.medium)
                .bg(palette.tooltip)
                .text_color(palette.tooltip_text)
                .text_size(px(12.0))
                .line_height(relative(1.45))
                .shadow(tokens.elevation.floating.clone())
                .children(title)
                .child(
                    div()
                        .id(TOOLTIP_BODY_ID)
                        .test_support()
                        .aria_label(self.body.clone())
                        .child(self.body.clone()),
                ),
        )
    }
}
