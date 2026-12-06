//! Typography helpers: one constructor per step of the type scale.

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div,
};

use crate::theme::{TextToken, Tokens, Tone, TypeScale};

/// A step of the type scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// 17 / 600, screen titles.
    Title,
    /// 16 / 600, modal titles.
    ModalTitle,
    /// 15.5 / 600, dialog titles.
    DialogTitle,
    /// 14 / 600, section headings.
    Section,
    /// 13 / 400, body text.
    Body,
    /// 12 / 500, labels.
    Label,
    /// 11.5 / 400, captions.
    Caption,
    /// 11 / 400 in the mono face, for names, metrics and paths.
    Mono,
}

impl TextStyle {
    /// The token of this step in `scale`.
    pub fn token(self, scale: &TypeScale) -> TextToken {
        match self {
            TextStyle::Title => scale.title,
            TextStyle::ModalTitle => scale.modal_title,
            TextStyle::DialogTitle => scale.dialog_title,
            TextStyle::Section => scale.section,
            TextStyle::Body => scale.body,
            TextStyle::Label => scale.label,
            TextStyle::Caption => scale.caption,
            TextStyle::Mono => scale.mono,
        }
    }
}

/// A run of text in one step of the type scale.
///
/// Props: the text, a tone (neutral by default), `truncate` (one line cut with
/// an ellipsis) and an element ID. A truncated or identified text reports its
/// full text as its accessibility label, so nothing is lost to the ellipsis.
#[derive(IntoElement)]
pub struct Text {
    style: TextStyle,
    text: SharedString,
    tone: Tone,
    truncate: bool,
    id: Option<ElementId>,
}

impl Text {
    /// A 17 / 600 title.
    pub fn title(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::Title, text)
    }

    /// A 16 / 600 modal title.
    pub fn modal_title(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::ModalTitle, text)
    }

    /// A 15.5 / 600 dialog title.
    pub fn dialog_title(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::DialogTitle, text)
    }

    /// A 14 / 600 section heading.
    pub fn section(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::Section, text)
    }

    /// 13 / 400 body text.
    pub fn body(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::Body, text)
    }

    /// A 12 / 500 label.
    pub fn label(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::Label, text)
    }

    /// An 11.5 / 400 caption.
    pub fn caption(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::Caption, text)
    }

    /// 11 / 400 mono text.
    pub fn mono(text: impl Into<SharedString>) -> Self {
        Self::new(TextStyle::Mono, text)
    }

    /// A text in the given step.
    pub fn new(style: TextStyle, text: impl Into<SharedString>) -> Self {
        Self {
            style,
            text: text.into(),
            tone: Tone::Neutral,
            truncate: false,
            id: None,
        }
    }

    /// The step this text draws in.
    pub fn style(&self) -> TextStyle {
        self.style
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Cuts the text to one line with an ellipsis; the full text stays in the
    /// accessibility label.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }

    /// Sets the element ID, so a test or a handler can find the text.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl RenderOnce for Text {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let token = self.style.token(&tokens.text);
        let color = tokens.palette.tone(self.tone);
        let base = div()
            .text_size(token.size)
            .font_weight(token.weight)
            .font_family(token.family())
            .text_color(color);
        let labelled = self.truncate || self.id.is_some();
        let base = if self.truncate { base.truncate() } else { base };
        if labelled {
            let id = self.id.unwrap_or_else(|| self.text.clone().into());
            base.id(id)
                .test_support()
                .aria_label(self.text.clone())
                .child(self.text)
                .into_any_element()
        } else {
            base.child(self.text).into_any_element()
        }
    }
}
