//! The type scale: Inter for text, JetBrains Mono for mono.

use gpui_kit::{FontWeight, Pixels, px};

/// Family name of the text face.
pub const TEXT_FAMILY: &str = "Inter";
/// Family name of the mono face.
pub const MONO_FAMILY: &str = "JetBrains Mono";

/// One step of the type scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextToken {
    /// Font size.
    pub size: Pixels,
    /// Font weight.
    pub weight: FontWeight,
    /// Whether the step uses the mono face.
    pub mono: bool,
}

impl TextToken {
    /// The family this step draws with.
    pub fn family(&self) -> &'static str {
        if self.mono { MONO_FAMILY } else { TEXT_FAMILY }
    }

    /// A token of `size` pixels, `weight`, in the mono face when `mono`.
    const fn new(size: f32, weight: FontWeight, mono: bool) -> TextToken {
        TextToken {
            size: px(size),
            weight,
            mono,
        }
    }
}

/// The named steps of the type scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    /// 17 / 600, screen titles.
    pub title: TextToken,
    /// 16 / 600, modal titles.
    pub modal_title: TextToken,
    /// 15.5 / 600, dialog titles.
    pub dialog_title: TextToken,
    /// 14 / 600, section headings.
    pub section: TextToken,
    /// 13 / 400, body text.
    pub body: TextToken,
    /// 12 / 500, labels.
    pub label: TextToken,
    /// 11.5 / 400, captions.
    pub caption: TextToken,
    /// 11 / 400, names, metrics and paths.
    pub mono: TextToken,
}

impl TypeScale {
    /// The scale of the Foundations artboard.
    pub const fn standard() -> Self {
        Self {
            title: TextToken::new(17.0, FontWeight::SEMIBOLD, false),
            modal_title: TextToken::new(16.0, FontWeight::SEMIBOLD, false),
            dialog_title: TextToken::new(15.5, FontWeight::SEMIBOLD, false),
            section: TextToken::new(14.0, FontWeight::SEMIBOLD, false),
            body: TextToken::new(13.0, FontWeight::NORMAL, false),
            label: TextToken::new(12.0, FontWeight::MEDIUM, false),
            caption: TextToken::new(11.5, FontWeight::NORMAL, false),
            mono: TextToken::new(11.0, FontWeight::NORMAL, true),
        }
    }
}
