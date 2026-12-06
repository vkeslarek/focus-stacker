//! `Badge`, `Tag` and `Indicator`: counts, labelled pills and status dots.

use gpui_kit::StatefulInteractiveElement as _;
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
    pub bg: Hsla,
    /// The text and dot.
    pub fg: Hsla,
}

impl TagColors {
    /// The colours of `tone`: a soft wash with the tone's own ink; neutral and
    /// muted sit on the hover grey.
    pub fn of(tone: Tone, p: &Palette) -> Self {
        let (bg, fg) = match tone {
            Tone::Neutral => (p.hover, p.text),
            Tone::Muted => (p.hover, p.text_secondary),
            Tone::Accent => (p.accent_soft, p.accent),
            Tone::Success => (p.success_soft, p.success),
            Tone::Warning => (p.warning_soft, p.warning),
            Tone::Danger => (p.danger_soft, p.danger),
        };
        Self { bg, fg }
    }
}

/// The two heights of a [`Tag`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TagSize {
    /// 20 px.
    #[default]
    Sm,
    /// 22 px.
    Md,
}

impl TagSize {
    /// The pill's height.
    pub fn height(self) -> Pixels {
        match self {
            TagSize::Sm => px(20.0),
            TagSize::Md => px(22.0),
        }
    }
}

/// A small labelled pill.
///
/// Props: the label, a tone, `dot` (a 6 px dot before the label), a size (Sm
/// 20 px or Md 22 px), `mono` and an optional element ID. With an ID the tag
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
            size: TagSize::Sm,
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

/// A 6 px round dot.
fn dot(color: Hsla) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .size(px(6.0))
        .rounded(px(3.0))
        .bg(color)
}

impl RenderOnce for Tag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = TagColors::of(self.tone, &Tokens::active(cx).palette);
        let height = self.size.height();
        let (size, padding) = match self.size {
            TagSize::Sm => (px(11.0), px(7.0)),
            TagSize::Md => (px(11.5), px(9.0)),
        };
        let pill = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.0))
            .h(height)
            .px(padding)
            .rounded(height / 2.0)
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_size(size)
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .when_mono(self.mono)
            .children(self.dot.then(|| dot(colors.fg)))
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

/// Switches a pill to the mono face.
trait WhenMono: Sized {
    fn when_mono(self, mono: bool) -> Self;
}

impl WhenMono for gpui_kit::Div {
    fn when_mono(self, mono: bool) -> Self {
        if mono {
            self.font_family(MONO_FAMILY)
        } else {
            self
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
    Sm,
    /// 24 px.
    Md,
}

impl BadgeSize {
    /// The pill's height.
    pub fn height(self) -> Pixels {
        match self {
            BadgeSize::Sm => px(18.0),
            BadgeSize::Md => px(24.0),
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
            size: BadgeSize::Sm,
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
        let p = Tokens::active(cx).palette;
        let (bg, fg, weight) = match self.tone {
            BadgeTone::OnFill => (hsla(0.0, 0.0, 1.0, 0.22), p.on_fill, FontWeight::BOLD),
            BadgeTone::Neutral => (p.hover, p.text_secondary, FontWeight::SEMIBOLD),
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
            .bg(bg)
            .text_color(fg)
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
}

impl RenderOnce for Indicator {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = Tokens::active(cx).palette.tone(self.tone);
        let row = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(dot(color))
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
