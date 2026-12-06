//! DS AC 1, 3-6: the tokens equal the Foundations artboard and the `tokens(light)`
//! set of the Main artboard, hex for hex.

use std::time::Duration;

use gpui_kit::{FontWeight, Hsla, px};
use ui_kit::theme::{Easing, Elevation, Mode, Motion, Palette, Radius, Space, Tokens, TypeScale};
use ui_kit_fixtures::ColourCode;

/// Assertions on the colour tokens.
struct TokenChecks;

impl TokenChecks {
    /// The alpha channel of `colour`.
    fn alpha(colour: Hsla) -> f32 {
        colour.a
    }

    /// Asserts that `colour` is the opaque colour `expected` (`#RRGGBB`), named `label`.
    fn assert_colour_code(label: &str, colour: Hsla, expected: &str) {
        assert_eq!(ColourCode::of(colour), expected, "{label}");
        assert!(
            (Self::alpha(colour) - 1.0).abs() < 1e-4,
            "{label} must be opaque"
        );
    }

    /// Asserts that `colour` is `expected` (`#RRGGBB`) with alpha `expected_alpha`, named `label`.
    fn assert_rgba(label: &str, colour: Hsla, expected: &str, expected_alpha: f32) {
        assert_eq!(ColourCode::of(colour), expected, "{label}");
        assert!(
            (Self::alpha(colour) - expected_alpha).abs() < 0.005,
            "{label} alpha {} != {expected_alpha}",
            Self::alpha(colour)
        );
    }
}

/// Every palette token of both variants equals the Foundations artboard and the `tokens(light)`
/// set of the Main artboard, hex for hex.
#[test]
fn tokens_match_foundations_palette_both_variants() {
    let dark = Palette::dark();
    TokenChecks::assert_colour_code("dark bg", dark.background, "#0D0E10");
    TokenChecks::assert_colour_code("dark panel", dark.panel, "#141518");
    TokenChecks::assert_colour_code("dark raised", dark.raised, "#1B1D21");
    TokenChecks::assert_colour_code("dark sunken", dark.sunken, "#09090B");
    TokenChecks::assert_colour_code("dark hover", dark.hover, "#23262B");
    TokenChecks::assert_colour_code("dark line", dark.line, "#272A30");
    TokenChecks::assert_colour_code("dark line_soft", dark.line_soft, "#1E2125");
    TokenChecks::assert_colour_code("dark text", dark.text, "#E9EBEE");
    TokenChecks::assert_colour_code("dark text_secondary", dark.text_secondary, "#A7ADB6");
    TokenChecks::assert_colour_code("dark text_tertiary", dark.text_tertiary, "#7F8690");
    TokenChecks::assert_colour_code("dark on_fill", dark.on_fill, "#FFFFFF");
    TokenChecks::assert_colour_code("dark accent", dark.accent, "#86A4FF");
    TokenChecks::assert_colour_code("dark accent_fill", dark.accent_fill, "#3A62DE");
    TokenChecks::assert_rgba("dark accent_soft", dark.accent_soft, "#86A4FF", 0.13);
    TokenChecks::assert_rgba("dark accent_line", dark.accent_line, "#86A4FF", 0.6);
    TokenChecks::assert_colour_code("dark success", dark.success, "#52C98F");
    TokenChecks::assert_rgba("dark success_soft", dark.success_soft, "#52C98F", 0.13);
    TokenChecks::assert_colour_code("dark warning", dark.warning, "#F1B34D");
    TokenChecks::assert_rgba("dark warning_soft", dark.warning_soft, "#F1B34D", 0.13);
    TokenChecks::assert_rgba("dark warning_line", dark.warning_line, "#F1B34D", 0.5);
    TokenChecks::assert_colour_code("dark danger", dark.danger, "#F47A73");
    TokenChecks::assert_rgba("dark danger_soft", dark.danger_soft, "#F47A73", 0.13);
    TokenChecks::assert_rgba("dark danger_line", dark.danger_line, "#F47A73", 0.6);
    TokenChecks::assert_colour_code("dark danger_fill", dark.danger_fill, "#C43D36");
    TokenChecks::assert_rgba("dark scrim", dark.scrim, "#030406", 0.66);
    TokenChecks::assert_colour_code("dark tooltip", dark.tooltip, "#EDEFF2");
    TokenChecks::assert_colour_code("dark tooltip_text", dark.tooltip_text, "#111317");
    TokenChecks::assert_colour_code("dark skeleton", dark.skeleton, "#1F2226");
    TokenChecks::assert_colour_code("dark track_off", dark.track_off, "#3A3E45");

    let light = Palette::light();
    TokenChecks::assert_colour_code("light bg", light.background, "#F3F4F6");
    TokenChecks::assert_colour_code("light panel", light.panel, "#FFFFFF");
    TokenChecks::assert_colour_code("light raised", light.raised, "#FFFFFF");
    TokenChecks::assert_colour_code("light sunken", light.sunken, "#E9EBEF");
    TokenChecks::assert_colour_code("light hover", light.hover, "#ECEEF1");
    TokenChecks::assert_colour_code("light line", light.line, "#DCDFE4");
    TokenChecks::assert_colour_code("light line_soft", light.line_soft, "#E6E8EC");
    TokenChecks::assert_colour_code("light text", light.text, "#15171B");
    TokenChecks::assert_colour_code("light text_secondary", light.text_secondary, "#4B525C");
    TokenChecks::assert_colour_code("light text_tertiary", light.text_tertiary, "#666E78");
    TokenChecks::assert_colour_code("light on_fill", light.on_fill, "#FFFFFF");
    TokenChecks::assert_colour_code("light accent", light.accent, "#2E5BD6");
    TokenChecks::assert_colour_code("light accent_fill", light.accent_fill, "#2E5BD6");
    TokenChecks::assert_rgba("light accent_soft", light.accent_soft, "#2E5BD6", 0.10);
    TokenChecks::assert_rgba("light accent_line", light.accent_line, "#2E5BD6", 0.55);
    TokenChecks::assert_colour_code("light success", light.success, "#16804D");
    TokenChecks::assert_rgba("light success_soft", light.success_soft, "#16804D", 0.11);
    TokenChecks::assert_colour_code("light warning", light.warning, "#955800");
    TokenChecks::assert_rgba("light warning_soft", light.warning_soft, "#D68C14", 0.15);
    TokenChecks::assert_rgba("light warning_line", light.warning_line, "#D68C14", 0.55);
    TokenChecks::assert_colour_code("light danger", light.danger, "#C2382F");
    TokenChecks::assert_rgba("light danger_soft", light.danger_soft, "#C2382F", 0.10);
    TokenChecks::assert_rgba("light danger_line", light.danger_line, "#C2382F", 0.6);
    TokenChecks::assert_colour_code("light danger_fill", light.danger_fill, "#C2382F");
    TokenChecks::assert_rgba("light scrim", light.scrim, "#121418", 0.36);
    TokenChecks::assert_colour_code("light tooltip", light.tooltip, "#1B1D22");
    TokenChecks::assert_colour_code("light tooltip_text", light.tooltip_text, "#F2F3F5");
    TokenChecks::assert_colour_code("light skeleton", light.skeleton, "#E1E4E8");
    TokenChecks::assert_colour_code("light track_off", light.track_off, "#C8CCD2");

    assert_eq!(Tokens::new(Mode::Dark).palette, dark);
    assert_eq!(Tokens::new(Mode::Light).palette, light);
    assert_eq!(Mode::default(), Mode::Dark, "the app starts dark");
}

/// The type scale has the sizes, weights and faces of the Foundations artboard.
#[test]
fn type_scale_matches_foundations() {
    let scale = TypeScale::standard();
    let cases = [
        ("title", scale.title, 17.0, FontWeight::SEMIBOLD, false),
        ("section", scale.section, 14.0, FontWeight::SEMIBOLD, false),
        ("body", scale.body, 13.0, FontWeight::NORMAL, false),
        ("label", scale.label, 12.0, FontWeight::MEDIUM, false),
        ("caption", scale.caption, 11.5, FontWeight::NORMAL, false),
        ("mono", scale.mono, 11.0, FontWeight::NORMAL, true),
        (
            "modal_title",
            scale.modal_title,
            16.0,
            FontWeight::SEMIBOLD,
            false,
        ),
        (
            "dialog_title",
            scale.dialog_title,
            15.5,
            FontWeight::SEMIBOLD,
            false,
        ),
    ];
    for (name, token, size, weight, mono) in cases {
        assert_eq!(token.size, px(size), "{name} size");
        assert_eq!(token.weight, weight, "{name} weight");
        assert_eq!(token.mono, mono, "{name} face");
    }
    assert_eq!(scale.body.family(), "Inter");
    assert_eq!(scale.mono.family(), "JetBrains Mono");
}

/// The spacing and radius steps are the Foundations values.
#[test]
fn spacing_and_radii_tokens() {
    let space = Space::standard();
    assert_eq!(
        [
            space.extra_small,
            space.small,
            space.medium,
            space.large,
            space.extra_large,
            space.double_extra_large,
            space.triple_extra_large
        ],
        [
            px(4.0),
            px(8.0),
            px(12.0),
            px(16.0),
            px(20.0),
            px(28.0),
            px(40.0)
        ]
    );
    let radius = Radius::standard();
    assert_eq!(
        [
            radius.extra_small,
            radius.small,
            radius.medium,
            radius.large,
            radius.extra_large,
            radius.dialog,
            radius.modal
        ],
        [
            px(5.0),
            px(6.0),
            px(8.0),
            px(10.0),
            px(12.0),
            px(14.0),
            px(16.0)
        ]
    );
}

/// The elevation shadows of both modes and the dark scrim opacity are the Foundations values.
#[test]
fn elevation_and_scrim_tokens() {
    let dark = Elevation::of(Mode::Dark);
    assert_eq!(dark.line_width, px(1.0));
    assert!(dark.flat.is_empty(), "flat has a line and no shadow");

    assert_eq!(dark.floating.len(), 1);
    let floating_shadow = &dark.floating[0];
    assert_eq!(
        (
            floating_shadow.offset.x,
            floating_shadow.offset.y,
            floating_shadow.blur_radius
        ),
        (px(0.0), px(12.0), px(32.0))
    );
    assert!((floating_shadow.color.a - 0.5).abs() < 1e-4 && floating_shadow.color.l == 0.0);

    assert_eq!(dark.modal.len(), 2);
    let (first_shadow, second_shadow) = (&dark.modal[0], &dark.modal[1]);
    assert_eq!(
        (first_shadow.offset.y, first_shadow.blur_radius),
        (px(24.0), px(64.0))
    );
    assert!((first_shadow.color.a - 0.55).abs() < 1e-4);
    assert_eq!(
        (second_shadow.offset.y, second_shadow.blur_radius),
        (px(2.0), px(8.0))
    );
    assert!((second_shadow.color.a - 0.35).abs() < 1e-4);

    let light = Elevation::of(Mode::Light);
    assert_eq!(
        (light.modal[0].offset.y, light.modal[0].blur_radius),
        (px(18.0), px(48.0))
    );
    assert_eq!(
        (light.modal[1].offset.y, light.modal[1].blur_radius),
        (px(2.0), px(6.0))
    );
    assert_eq!(ColourCode::of(light.modal[0].color), "#10141C");

    assert!(
        (Palette::dark().scrim.a - 0.66).abs() < 0.005,
        "scrim is 66% in dark"
    );
}

/// The motion token lasts 140 ms with ease-out, and progress bars update without easing.
#[test]
fn motion_token_is_140_milliseconds_ease_out() {
    let motion = Motion::standard();
    assert_eq!(motion.duration, Duration::from_millis(140));
    assert_eq!(motion.easing, Easing::EaseOut);
    assert!(
        !motion.progress_eased,
        "progress bars update without easing"
    );
    assert!(motion.easing.apply(0.0).abs() < 1e-3);
    assert!((motion.easing.apply(1.0) - 1.0).abs() < 1e-3);
    // ease-out is fast at the start: past the linear value at the midpoint.
    assert!(motion.easing.apply(0.5) > 0.6);
    assert!(motion.easing.apply(0.25) < motion.easing.apply(0.75));
}
