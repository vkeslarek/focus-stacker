//! Spacing, radii, elevation and motion tokens.

use std::time::Duration;

use gpui_kit::{BoxShadow, Hsla, Pixels, hsla, point, px};

use super::Mode;

/// Spacing on a 4 px base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// 4 px: icon to label, inside chips.
    pub xs: Pixels,
    /// 8 px: button gaps, toolbar items.
    pub sm: Pixels,
    /// 12 px: grid column gap.
    pub md: Pixels,
    /// 16 px: card padding, dialog gaps.
    pub lg: Pixels,
    /// 20 px: content top padding.
    pub xl: Pixels,
    /// 28 px: content sides, between sections.
    pub xxl: Pixels,
    /// 40 px: large empty-state spacing.
    pub xxxl: Pixels,
}

impl Space {
    /// The spacing scale.
    pub const fn standard() -> Self {
        Self {
            xs: px(4.0),
            sm: px(8.0),
            md: px(12.0),
            lg: px(16.0),
            xl: px(20.0),
            xxl: px(28.0),
            xxxl: px(40.0),
        }
    }
}

/// Corner radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radius {
    /// 5 px: checkbox, small badges.
    pub xs: Pixels,
    /// 6 px: image inside a tile.
    pub sm: Pixels,
    /// 8 px: buttons, inputs.
    pub md: Pixels,
    /// 10 px: tiles, cards of media.
    pub lg: Pixels,
    /// 12 px: cards, floating bars, strips.
    pub xl: Pixels,
    /// 14 px: dialogs.
    pub dialog: Pixels,
    /// 16 px: modals.
    pub modal: Pixels,
}

impl Radius {
    /// The radius scale.
    pub const fn standard() -> Self {
        Self {
            xs: px(5.0),
            sm: px(6.0),
            md: px(8.0),
            lg: px(10.0),
            xl: px(12.0),
            dialog: px(14.0),
            modal: px(16.0),
        }
    }
}

/// The three elevations: flat, floating and modal.
#[derive(Clone, Debug, PartialEq)]
pub struct Elevation {
    /// Width of the line that carries a flat surface.
    pub line_width: Pixels,
    /// Flat surfaces draw a line and no shadow.
    pub flat: Vec<BoxShadow>,
    /// Selection bar, tooltip, drag ghost.
    pub floating: Vec<BoxShadow>,
    /// Dialogs and modals.
    pub modal: Vec<BoxShadow>,
}

impl Elevation {
    /// A shadow of this elevation system: no spread, offset `y` down, blurred by `blur`.
    fn shadow(y: f32, blur: f32, color: Hsla) -> BoxShadow {
        BoxShadow {
            color,
            offset: point(px(0.0), px(y)),
            blur_radius: px(blur),
            spread_radius: px(0.0),
            inset: false,
        }
    }

    /// The elevations of a mode; the floating shadow is the same in both.
    pub fn of(mode: Mode) -> Self {
        let black = |a: f32| hsla(0.0, 0.0, 0.0, a);
        let ink = |a: f32| {
            // rgb(16, 20, 28), the light theme's shadow colour.
            let mut c: Hsla = gpui_kit::Rgba {
                r: 16.0 / 255.0,
                g: 20.0 / 255.0,
                b: 28.0 / 255.0,
                a,
            }
            .into();
            c.a = a;
            c
        };
        let modal = match mode {
            Mode::Dark => vec![
                Self::shadow(24.0, 64.0, black(0.55)),
                Self::shadow(2.0, 8.0, black(0.35)),
            ],
            Mode::Light => vec![
                Self::shadow(18.0, 48.0, ink(0.16)),
                Self::shadow(2.0, 6.0, ink(0.08)),
            ],
        };
        Self {
            line_width: px(1.0),
            flat: Vec::new(),
            floating: vec![Self::shadow(12.0, 32.0, black(0.5))],
            modal,
        }
    }
}

/// How motion eases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    /// CSS `ease-out`: cubic-bezier(0, 0, 0.58, 1).
    EaseOut,
}

impl Easing {
    /// Maps linear progress `t` in `0.0..=1.0` to eased progress.
    pub fn apply(self, t: f32) -> f32 {
        match self {
            Easing::EaseOut => {
                let t = t.clamp(0.0, 1.0);
                // Solve x(s) = t for the bezier parameter s, then read y(s).
                let bezier = |a: f32, b: f32, s: f32| {
                    let u = 1.0 - s;
                    3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
                };
                let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
                for _ in 0..32 {
                    let mid = (lo + hi) / 2.0;
                    if bezier(0.0, 0.58, mid) < t {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                bezier(0.0, 1.0, (lo + hi) / 2.0)
            }
        }
    }
}

/// Motion for hover, selection and panel open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// 140 ms.
    pub duration: Duration,
    /// Ease-out.
    pub easing: Easing,
    /// Progress bars update without easing.
    pub progress_eased: bool,
}

impl Motion {
    /// The motion of the design.
    pub const fn standard() -> Self {
        Self {
            duration: Duration::from_millis(140),
            easing: Easing::EaseOut,
            progress_eased: false,
        }
    }
}
