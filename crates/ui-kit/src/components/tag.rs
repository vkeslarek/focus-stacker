//! `Badge`, `Tag` and `Indicator`: counts, labelled pills and status dots.

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, SharedString, Styled as _, TestSupportExt as _, Window, div, hsla, px,
};

use crate::components::{Text, TextStyle};
use crate::theme::{MONO_FAMILY, Palette, Tokens, Tone};

/// The fill and text colours of a [`Tag`] tone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TagColors {
    /// The pill's wash.
    pub background: Hsla,
    /// The text and dot.
    pub foreground: Hsla,
}

impl TagColors {
    /// The colours of `tone`: a soft wash with the tone's own ink; neutral and
    /// muted sit on the hover grey.
    pub fn of(tone: Tone, palette: &Palette) -> Self {
        let (background, foreground) = match tone {
            Tone::Neutral => (palette.hover, palette.text),
            Tone::Muted => (palette.hover, palette.text_secondary),
            Tone::Accent => (palette.accent_soft, palette.accent),
            Tone::Success => (palette.success_soft, palette.success),
            Tone::Warning => (palette.warning_soft, palette.warning),
            Tone::Danger => (palette.danger_soft, palette.danger),
        };
        Self {
            background,
            foreground,
        }
    }
}

/// The two heights of a [`Tag`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TagSize {
    /// 20 px.
    #[default]
    Small,
    /// 22 px.
    Medium,
}

impl TagSize {
    /// The pill's height.
    pub fn height(self) -> Pixels {
        match self {
            TagSize::Small => px(20.0),
            TagSize::Medium => px(22.0),
        }
    }
}

/// A small labelled pill.
///
/// Props: the label, a tone, `dot` (a 6 px dot before the label), a size (Small
/// 20 px or Medium 22 px), `mono` and an optional element ID. With an ID the tag
/// reports its label to the accessibility tree.
#[derive(IntoElement)]
pub struct Tag {
    label: SharedString,
    tone: Tone,
    dot: bool,
    size: TagSize,
    mono: bool,
    id: Option<ElementId>,
}

impl Tag {
    /// A neutral small tag.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            dot: false,
            size: TagSize::Small,
            mono: false,
            id: None,
        }
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Draws a dot before the label.
    pub fn dot(mut self, dot: bool) -> Self {
        self.dot = dot;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: TagSize) -> Self {
        self.size = size;
        self
    }

    /// Draws the label in the mono face.
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// Sets the element ID, so a test or a handler can find the tag.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl RenderOnce for Tag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = TagColors::of(self.tone, &Tokens::active(cx).palette);
        let height = self.size.height();
        let (size, padding) = match self.size {
            TagSize::Small => (px(11.0), px(7.0)),
            TagSize::Medium => (px(11.5), px(9.0)),
        };
        let pill = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.0))
            .h(height)
            .px(padding)
            .rounded(height / 2.0)
            .bg(colors.background)
            .text_color(colors.foreground)
            .text_size(size)
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .when(self.mono, |pill| pill.font_family(MONO_FAMILY))
            .children(self.dot.then(|| Indicator::dot(colors.foreground)))
            .child(self.label.clone());
        match self.id {
            Some(id) => pill
                .id(id)
                .test_support()
                .aria_label(self.label)
                .into_any_element(),
            None => pill.into_any_element(),
        }
    }
}

/// The tone of a [`Badge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeTone {
    /// Translucent white on a filled surface such as a primary button.
    #[default]
    OnFill,
    /// The hover grey with secondary text.
    Neutral,
}

/// The two sizes of a [`Badge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeSize {
    /// 18 px.
    #[default]
    Small,
    /// 24 px.
    Medium,
}

impl BadgeSize {
    /// The pill's height.
    pub fn height(self) -> Pixels {
        match self {
            BadgeSize::Small => px(18.0),
            BadgeSize::Medium => px(24.0),
        }
    }
}

/// A count pill.
///
/// Props: the count, a tone (on-fill or neutral), a size (18 or 24 px) and an
/// optional element ID; with an ID the badge reports its count as its label.
#[derive(IntoElement)]
pub struct Badge {
    count: usize,
    tone: BadgeTone,
    size: BadgeSize,
    id: Option<ElementId>,
}

impl Badge {
    /// An 18 px on-fill badge.
    pub fn new(count: usize) -> Self {
        Self {
            count,
            tone: BadgeTone::OnFill,
            size: BadgeSize::Small,
            id: None,
        }
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the size.
    pub fn size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the element ID.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let (background, foreground, weight) = match self.tone {
            BadgeTone::OnFill => (hsla(0.0, 0.0, 1.0, 0.22), palette.on_fill, FontWeight::BOLD),
            BadgeTone::Neutral => (palette.hover, palette.text_secondary, FontWeight::SEMIBOLD),
        };
        let height = self.size.height();
        let text = self.count.to_string();
        let pill = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .min_w(height)
            .h(height)
            .px(px(5.0))
            .rounded(height / 2.0)
            .bg(background)
            .text_color(foreground)
            .text_size(px(11.0))
            .font_weight(weight)
            .child(text.clone());
        match self.id {
            Some(id) => pill
                .id(id)
                .test_support()
                .aria_label(text)
                .into_any_element(),
            None => pill.into_any_element(),
        }
    }
}

/// A dot with a label, such as a legend entry.
///
/// Props: the label and a tone. The dot is 6 px in the tone's colour; the
/// label is a caption in the secondary text colour.
#[derive(IntoElement)]
pub struct Indicator {
    label: SharedString,
    tone: Tone,
    id: Option<ElementId>,
}

impl Indicator {
    /// A neutral indicator.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            id: None,
        }
    }

    /// Sets the tone of the dot.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the element ID; the label is then the accessibility label.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// A 6 px round dot.
    fn dot(color: Hsla) -> impl IntoElement {
        div()
            .flex_shrink_0()
            .size(px(6.0))
            .rounded(px(3.0))
            .bg(color)
    }
}

impl RenderOnce for Indicator {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = Tokens::active(cx).palette.tone(self.tone);
        let row = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(Indicator::dot(color))
            .child(Text::new(TextStyle::Caption, self.label.clone()).tone(Tone::Muted));
        match self.id {
            Some(id) => row
                .id(id)
                .test_support()
                .aria_label(self.label)
                .into_any_element(),
            None => row.into_any_element(),
        }
    }
}
