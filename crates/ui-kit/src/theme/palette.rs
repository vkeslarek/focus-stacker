//! Colour tokens of the design's Foundations palette, dark and light.

use gpui_kit::{Hsla, Rgba};

use super::{Mode, Tone};

/// Every colour the interface draws with.
///
/// Greys carry the interface; the accent appears only on selection, keyboard highlight and
/// the primary action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Window and content area.
    pub background: Hsla,
    /// Toolbar, status bar, tiles and wizard surfaces.
    pub panel: Hsla,
    /// Buttons, dialogs, floating bars and cards.
    pub raised: Hsla,
    /// Wells sunk below the background.
    pub sunken: Hsla,
    /// Hover fill and progress tracks.
    pub hover: Hsla,
    /// Borders and dividers.
    pub line: Hsla,
    /// Fainter borders between rows.
    pub line_soft: Hsla,
    /// Titles and body text.
    pub text: Hsla,
    /// Counts, helper text and inactive labels.
    pub text_secondary: Hsla,
    /// Captions and ranges.
    pub text_tertiary: Hsla,
    /// Text on a filled accent or danger surface.
    pub on_fill: Hsla,
    /// Selection ring, keyboard highlight, drop target and links.
    pub accent: Hsla,
    /// Primary button, checkbox and switch fill.
    pub accent_fill: Hsla,
    /// Soft accent wash behind selected items.
    pub accent_soft: Hsla,
    /// Accent outline.
    pub accent_line: Hsla,
    /// Success text and marks.
    pub success: Hsla,
    /// Soft success wash.
    pub success_soft: Hsla,
    /// Warning text and marks.
    pub warning: Hsla,
    /// Soft warning wash.
    pub warning_soft: Hsla,
    /// Warning outline.
    pub warning_line: Hsla,
    /// Error text and marks.
    pub danger: Hsla,
    /// Soft error wash.
    pub danger_soft: Hsla,
    /// Error outline.
    pub danger_line: Hsla,
    /// Destructive button fill.
    pub danger_fill: Hsla,
    /// Flat overlay behind modal surfaces.
    pub scrim: Hsla,
    /// Tooltip surface (inverted).
    pub tooltip: Hsla,
    /// Tooltip text.
    pub tooltip_text: Hsla,
    /// Loading placeholder fill.
    pub skeleton: Hsla,
    /// Switch track when off.
    pub track_off: Hsla,
}

impl Palette {
    /// A colour from a `0xRRGGBB` value.
    fn colour_from_code(value: u32) -> Hsla {
        Self::alpha(value, 1.0)
    }

    /// A colour from a `0xRRGGBB` value and an opacity in `0.0..=1.0`.
    fn alpha(value: u32, opacity: f32) -> Hsla {
        Rgba {
            r: ((value >> 16) & 0xFF) as f32 / 255.0,
            g: ((value >> 8) & 0xFF) as f32 / 255.0,
            b: (value & 0xFF) as f32 / 255.0,
            a: opacity,
        }
        .into()
    }

    /// The dark palette, the default.
    pub fn dark() -> Self {
        Self {
            background: Self::colour_from_code(0x0D0E10),
            panel: Self::colour_from_code(0x141518),
            raised: Self::colour_from_code(0x1B1D21),
            sunken: Self::colour_from_code(0x09090B),
            hover: Self::colour_from_code(0x23262B),
            line: Self::colour_from_code(0x272A30),
            line_soft: Self::colour_from_code(0x1E2125),
            text: Self::colour_from_code(0xE9EBEE),
            text_secondary: Self::colour_from_code(0xA7ADB6),
            text_tertiary: Self::colour_from_code(0x7F8690),
            on_fill: Self::colour_from_code(0xFFFFFF),
            accent: Self::colour_from_code(0x86A4FF),
            accent_fill: Self::colour_from_code(0x3A62DE),
            accent_soft: Self::alpha(0x86A4FF, 0.13),
            accent_line: Self::alpha(0x86A4FF, 0.6),
            success: Self::colour_from_code(0x52C98F),
            success_soft: Self::alpha(0x52C98F, 0.13),
            warning: Self::colour_from_code(0xF1B34D),
            warning_soft: Self::alpha(0xF1B34D, 0.13),
            warning_line: Self::alpha(0xF1B34D, 0.5),
            danger: Self::colour_from_code(0xF47A73),
            danger_soft: Self::alpha(0xF47A73, 0.13),
            danger_line: Self::alpha(0xF47A73, 0.6),
            danger_fill: Self::colour_from_code(0xC43D36),
            scrim: Self::alpha(0x030406, 0.66),
            tooltip: Self::colour_from_code(0xEDEFF2),
            tooltip_text: Self::colour_from_code(0x111317),
            skeleton: Self::colour_from_code(0x1F2226),
            track_off: Self::colour_from_code(0x3A3E45),
        }
    }

    /// The light palette.
    pub fn light() -> Self {
        Self {
            background: Self::colour_from_code(0xF3F4F6),
            panel: Self::colour_from_code(0xFFFFFF),
            raised: Self::colour_from_code(0xFFFFFF),
            sunken: Self::colour_from_code(0xE9EBEF),
            hover: Self::colour_from_code(0xECEEF1),
            line: Self::colour_from_code(0xDCDFE4),
            line_soft: Self::colour_from_code(0xE6E8EC),
            text: Self::colour_from_code(0x15171B),
            text_secondary: Self::colour_from_code(0x4B525C),
            text_tertiary: Self::colour_from_code(0x666E78),
            on_fill: Self::colour_from_code(0xFFFFFF),
            accent: Self::colour_from_code(0x2E5BD6),
            accent_fill: Self::colour_from_code(0x2E5BD6),
            accent_soft: Self::alpha(0x2E5BD6, 0.10),
            accent_line: Self::alpha(0x2E5BD6, 0.55),
            success: Self::colour_from_code(0x16804D),
            success_soft: Self::alpha(0x16804D, 0.11),
            warning: Self::colour_from_code(0x955800),
            warning_soft: Self::alpha(0xD68C14, 0.15),
            warning_line: Self::alpha(0xD68C14, 0.55),
            danger: Self::colour_from_code(0xC2382F),
            danger_soft: Self::alpha(0xC2382F, 0.10),
            danger_line: Self::alpha(0xC2382F, 0.6),
            danger_fill: Self::colour_from_code(0xC2382F),
            scrim: Self::alpha(0x121418, 0.36),
            tooltip: Self::colour_from_code(0x1B1D22),
            tooltip_text: Self::colour_from_code(0xF2F3F5),
            skeleton: Self::colour_from_code(0xE1E4E8),
            track_off: Self::colour_from_code(0xC8CCD2),
        }
    }

    /// The text colour of a tone.
    pub fn tone(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Neutral => self.text,
            Tone::Muted => self.text_secondary,
            Tone::Accent => self.accent,
            Tone::Success => self.success,
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
        }
    }

    /// The wash behind an icon of `tone`.
    pub fn soft_tone(&self, tone: Tone) -> Hsla {
        match tone {
            Tone::Accent => self.accent_soft,
            Tone::Success => self.success_soft,
            Tone::Warning => self.warning_soft,
            Tone::Danger => self.danger_soft,
            Tone::Neutral | Tone::Muted => self.hover,
        }
    }

    /// The palette of a mode.
    pub fn of(mode: Mode) -> Self {
        match mode {
            Mode::Dark => Self::dark(),
            Mode::Light => Self::light(),
        }
    }
}
