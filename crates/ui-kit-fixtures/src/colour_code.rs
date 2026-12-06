//! Colours as the `#RRGGBB` text the tests compare.

/// Formats colours for assertions.
pub struct ColourCode;

impl ColourCode {
    /// `#RRGGBB` of a colour, ignoring alpha.
    pub fn of(colour: gpui_kit::Hsla) -> String {
        let colour: gpui_kit::Rgba = colour.into();
        let byte = |value: f32| (value * 255.0).round() as u8;
        format!(
            "#{:02X}{:02X}{:02X}",
            byte(colour.r),
            byte(colour.g),
            byte(colour.b)
        )
    }
}
