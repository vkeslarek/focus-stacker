//! Design tokens: colour, type, spacing, radii, elevation and motion.

mod gpui_map;
mod metrics;
mod palette;
mod typography;

use gpui_kit::{App, Global};

pub use gpui_map::{bundled_fonts, fonts_registered, init, set_mode};
pub use metrics::{Easing, Elevation, Motion, Radius, Space};
pub use palette::Palette;
pub use typography::{MONO_FAMILY, TEXT_FAMILY, TextToken, TypeScale};

/// The theme variant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// The default variant.
    #[default]
    Dark,
    /// The light variant.
    Light,
}

/// Semantic tone of a label, mark or surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Plain text colour.
    #[default]
    Neutral,
    /// Secondary text colour.
    Muted,
    /// Accent colour.
    Accent,
    /// Success colour.
    Success,
    /// Warning colour.
    Warning,
    /// Error colour.
    Danger,
}

/// Every token of one theme variant.
#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    /// Which variant these tokens belong to.
    pub mode: Mode,
    /// Colours.
    pub palette: Palette,
    /// Type scale.
    pub text: TypeScale,
    /// Spacing.
    pub space: Space,
    /// Corner radii.
    pub radius: Radius,
    /// Elevations.
    pub elevation: Elevation,
    /// Motion.
    pub motion: Motion,
}

impl Tokens {
    /// The tokens of a mode.
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            palette: Palette::of(mode),
            text: TypeScale::standard(),
            space: Space::standard(),
            radius: Radius::standard(),
            elevation: Elevation::of(mode),
            motion: Motion::standard(),
        }
    }
}

impl Global for Tokens {}

/// Reads the installed tokens.
pub trait ActiveTokens {
    /// The tokens installed by `init` or `set_mode`.
    fn tokens(&self) -> &Tokens;
}

impl ActiveTokens for App {
    fn tokens(&self) -> &Tokens {
        self.global::<Tokens>()
    }
}
