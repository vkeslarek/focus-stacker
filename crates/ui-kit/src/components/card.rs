//! `Card`, `Callout`, `Alert` and `EmptyState`: panels and notices.

use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};

use crate::components::{ProgressBar, Text, TextStyle};
use crate::icon::{Icon, IconName};
use crate::theme::{Palette, Tokens, Tone};

/// A panel container.
///
/// Props: element ID, padding (16 px by default) and an optional outline
/// tone (a danger outline marks a failed panel). It takes children.
#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
    padding: gpui_kit::Pixels,
    outline: Option<Tone>,
    children: Vec<AnyElement>,
}

impl Card {
    /// The border of a card: the soft line, or the tone's own line when the
    /// card is outlined.
    pub fn border_color(outline: Option<Tone>, palette: &Palette) -> Hsla {
        match outline {
            None => palette.line_soft,
            Some(Tone::Danger) => palette.danger_line,
            Some(Tone::Warning) => palette.warning_line,
            Some(Tone::Accent) => palette.accent_line,
            Some(Tone::Success) => palette.success,
            Some(Tone::Neutral | Tone::Muted) => palette.line,
        }
    }

    /// A card with 16 px padding.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            padding: px(16.0),
            outline: None,
            children: Vec::new(),
        }
    }

    /// Sets the padding.
    pub fn padding(mut self, padding: gpui_kit::Pixels) -> Self {
        self.padding = padding;
        self
    }

    /// Outlines the card in `tone`.
    pub fn outline(mut self, tone: Tone) -> Self {
        self.outline = Some(tone);
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        div()
            .id(self.id)
            .test_support()
            .rounded(tokens.radius.extra_large)
            .border_1()
            .border_color(Card::border_color(self.outline, &palette))
            .bg(palette.panel)
            .p(self.padding)
            .children(self.children)
    }
}

/// An inline notice with an icon tile.
///
/// Props: element ID, icon, title, an optional body line, an optional
/// progress (fraction and value text, drawn as a 4 px bar under the title
/// row) and an optional action element. IDs: `(id, "title")`, `(id, "body")`,
/// `(id, "value")`, `(id, "icon")` and the bar `(id, "progress")`.
#[derive(IntoElement)]
pub struct Callout {
    id: ElementId,
    icon: IconName,
    title: SharedString,
    body: Option<SharedString>,
    progress: Option<(f32, SharedString)>,
    action: Option<AnyElement>,
}

impl Callout {
    /// A notice with a title.
    pub fn new(id: impl Into<ElementId>, icon: IconName, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            title: title.into(),
            body: None,
            progress: None,
            action: None,
        }
    }

    /// Adds the body line.
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Adds a progress bar at `fraction` with its value text.
    pub fn progress(mut self, fraction: f32, value: impl Into<SharedString>) -> Self {
        self.progress = Some((fraction, value.into()));
        self
    }

    /// Adds the action on the right.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for Callout {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let title_row = div()
            .flex()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .id(part("title"))
                    .test_support()
                    .aria_label(self.title.clone())
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .children(self.progress.as_ref().map(|(_, value)| {
                Text::mono(value.clone())
                    .tone(Tone::Muted)
                    .id(part("value"))
            }));
        let column = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(title_row)
            .children(
                self.progress
                    .as_ref()
                    .map(|(fraction, _)| ProgressBar::new(part("progress"), *fraction)),
            )
            .children(self.body.map(|body| {
                Text::new(TextStyle::Caption, body.clone())
                    .tone(Tone::Muted)
                    .id(part("body"))
            }));
        let tile = div()
            .id(part("icon"))
            .test_support()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(36.0))
            .rounded(px(10.0))
            .bg(palette.accent_soft)
            .child(Icon::new(self.icon).size(px(18.0)).color(palette.accent));
        Card::new(self.id).padding(px(14.0)).child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .child(tile)
                .child(column)
                .children(self.action),
        )
    }
}

/// An inline error or warning.
///
/// Props: element ID, tone (danger by default), title and message. It reports
/// the title as its label and the message as its description. IDs:
/// `(id, "title")` and `(id, "message")`.
#[derive(IntoElement)]
pub struct Alert {
    id: ElementId,
    tone: Tone,
    title: SharedString,
    message: SharedString,
}

impl Alert {
    /// A danger alert.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            tone: Tone::Danger,
            title: title.into(),
            message: message.into(),
        }
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

impl RenderOnce for Alert {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let tone_colour = palette.tone(self.tone);
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let icon = if self.tone == Tone::Danger {
            IconName::AlertCircle
        } else {
            IconName::AlertTriangle
        };
        div()
            .id(self.id.clone())
            .test_support()
            .aria_label(self.title.clone())
            .aria_description(self.message.clone())
            .flex()
            .items_start()
            .gap(px(10.0))
            .px(px(14.0))
            .py(px(12.0))
            .rounded(tokens.radius.large)
            .border_1()
            .border_color(Card::border_color(Some(self.tone), &palette))
            .bg(palette.soft_tone(self.tone))
            .child(Icon::new(icon).size(px(16.0)).color(tone_colour))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .id(part("title"))
                            .test_support()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tone_colour)
                            .child(self.title),
                    )
                    .child(
                        Text::new(TextStyle::Body, self.message)
                            .tone(Tone::Muted)
                            .id(part("message")),
                    ),
            )
    }
}

/// A centred "nothing here" panel.
///
/// Props: element ID, icon, title, a body (at most 380 px wide) and an
/// optional action element. IDs: `(id, "icon")` (a 64 px circle),
/// `(id, "title")` and `(id, "body")`.
#[derive(IntoElement)]
pub struct EmptyState {
    id: ElementId,
    icon: IconName,
    title: SharedString,
    body: SharedString,
    action: Option<AnyElement>,
}

impl EmptyState {
    /// An empty state with an icon, a title and a body.
    pub fn new(
        id: impl Into<ElementId>,
        icon: IconName,
        title: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            title: title.into(),
            body: body.into(),
            action: None,
        }
    }

    /// Adds the action under the text.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .px(px(24.0))
            .py(px(48.0))
            .child(
                div()
                    .id(part("icon"))
                    .test_support()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(64.0))
                    .rounded(px(32.0))
                    .bg(palette.panel)
                    .border_1()
                    .border_color(palette.line)
                    .child(
                        Icon::new(self.icon)
                            .size(px(28.0))
                            .color(palette.text_tertiary),
                    ),
            )
            .child(
                div()
                    .mt(px(8.0))
                    .child(Text::title(self.title.clone()).id(part("title"))),
            )
            .child(
                div().max_w(px(380.0)).text_center().child(
                    Text::body(self.body.clone())
                        .tone(Tone::Muted)
                        .id(part("body")),
                ),
            )
            .children(self.action.map(|action| div().mt(px(6.0)).child(action)))
    }
}
