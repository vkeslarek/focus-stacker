//! DS AC 1, 3-6: the tokens equal the Foundations artboard and the `tokens(light)`
//! set of the Main artboard, hex for hex.

use std::time::Duration;

use gpui_kit::{FontWeight, Hsla, Rgba, px};
use ui_kit::theme::{Easing, Elevation, Mode, Motion, Palette, Radius, Space, Tokens, TypeScale};

/// `#RRGGBB` of a colour, ignoring alpha.
fn hex(c: Hsla) -> String {
    let c: Rgba = c.into();
    let byte = |v: f32| (v * 255.0).round() as u8;
    format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b))
}

fn alpha(c: Hsla) -> f32 {
    c.a
}

fn assert_hex(label: &str, c: Hsla, expected: &str) {
    assert_eq!(hex(c), expected, "{label}");
    assert!((alpha(c) - 1.0).abs() < 1e-4, "{label} must be opaque");
}

fn assert_rgba(label: &str, c: Hsla, expected: &str, a: f32) {
    assert_eq!(hex(c), expected, "{label}");
    assert!(
        (alpha(c) - a).abs() < 0.005,
        "{label} alpha {} != {a}",
        alpha(c)
    );
}

#[test]
fn tokens_match_foundations_palette_both_variants() {
    let d = Palette::dark();
    assert_hex("dark bg", d.bg, "#0D0E10");
    assert_hex("dark panel", d.panel, "#141518");
    assert_hex("dark raised", d.raised, "#1B1D21");
    assert_hex("dark sunken", d.sunken, "#09090B");
    assert_hex("dark hover", d.hover, "#23262B");
    assert_hex("dark line", d.line, "#272A30");
    assert_hex("dark line_soft", d.line_soft, "#1E2125");
    assert_hex("dark text", d.text, "#E9EBEE");
    assert_hex("dark text_secondary", d.text_secondary, "#A7ADB6");
    assert_hex("dark text_tertiary", d.text_tertiary, "#7F8690");
    assert_hex("dark on_fill", d.on_fill, "#FFFFFF");
    assert_hex("dark accent", d.accent, "#86A4FF");
    assert_hex("dark accent_fill", d.accent_fill, "#3A62DE");
    assert_rgba("dark accent_soft", d.accent_soft, "#86A4FF", 0.13);
    assert_rgba("dark accent_line", d.accent_line, "#86A4FF", 0.6);
    assert_hex("dark success", d.success, "#52C98F");
    assert_rgba("dark success_soft", d.success_soft, "#52C98F", 0.13);
    assert_hex("dark warning", d.warning, "#F1B34D");
    assert_rgba("dark warning_soft", d.warning_soft, "#F1B34D", 0.13);
    assert_rgba("dark warning_line", d.warning_line, "#F1B34D", 0.5);
    assert_hex("dark danger", d.danger, "#F47A73");
    assert_rgba("dark danger_soft", d.danger_soft, "#F47A73", 0.13);
    assert_rgba("dark danger_line", d.danger_line, "#F47A73", 0.6);
    assert_hex("dark danger_fill", d.danger_fill, "#C43D36");
    assert_rgba("dark scrim", d.scrim, "#030406", 0.66);
    assert_hex("dark tooltip", d.tooltip, "#EDEFF2");
    assert_hex("dark tooltip_text", d.tooltip_text, "#111317");
    assert_hex("dark skeleton", d.skeleton, "#1F2226");
    assert_hex("dark track_off", d.track_off, "#3A3E45");

    let l = Palette::light();
    assert_hex("light bg", l.bg, "#F3F4F6");
    assert_hex("light panel", l.panel, "#FFFFFF");
    assert_hex("light raised", l.raised, "#FFFFFF");
    assert_hex("light sunken", l.sunken, "#E9EBEF");
    assert_hex("light hover", l.hover, "#ECEEF1");
    assert_hex("light line", l.line, "#DCDFE4");
    assert_hex("light line_soft", l.line_soft, "#E6E8EC");
    assert_hex("light text", l.text, "#15171B");
    assert_hex("light text_secondary", l.text_secondary, "#4B525C");
    assert_hex("light text_tertiary", l.text_tertiary, "#666E78");
    assert_hex("light on_fill", l.on_fill, "#FFFFFF");
    assert_hex("light accent", l.accent, "#2E5BD6");
    assert_hex("light accent_fill", l.accent_fill, "#2E5BD6");
    assert_rgba("light accent_soft", l.accent_soft, "#2E5BD6", 0.10);
    assert_rgba("light accent_line", l.accent_line, "#2E5BD6", 0.55);
    assert_hex("light success", l.success, "#16804D");
    assert_rgba("light success_soft", l.success_soft, "#16804D", 0.11);
    assert_hex("light warning", l.warning, "#955800");
    assert_rgba("light warning_soft", l.warning_soft, "#D68C14", 0.15);
    assert_rgba("light warning_line", l.warning_line, "#D68C14", 0.55);
    assert_hex("light danger", l.danger, "#C2382F");
    assert_rgba("light danger_soft", l.danger_soft, "#C2382F", 0.10);
    assert_rgba("light danger_line", l.danger_line, "#C2382F", 0.6);
    assert_hex("light danger_fill", l.danger_fill, "#C2382F");
    assert_rgba("light scrim", l.scrim, "#121418", 0.36);
    assert_hex("light tooltip", l.tooltip, "#1B1D22");
    assert_hex("light tooltip_text", l.tooltip_text, "#F2F3F5");
    assert_hex("light skeleton", l.skeleton, "#E1E4E8");
    assert_hex("light track_off", l.track_off, "#C8CCD2");

    assert_eq!(Tokens::new(Mode::Dark).palette, d);
    assert_eq!(Tokens::new(Mode::Light).palette, l);
    assert_eq!(Mode::default(), Mode::Dark, "the app starts dark");
}

#[test]
fn type_scale_matches_foundations() {
    let t = TypeScale::standard();
    let cases = [
        ("title", t.title, 17.0, FontWeight::SEMIBOLD, false),
        ("section", t.section, 14.0, FontWeight::SEMIBOLD, false),
        ("body", t.body, 13.0, FontWeight::NORMAL, false),
        ("label", t.label, 12.0, FontWeight::MEDIUM, false),
        ("caption", t.caption, 11.5, FontWeight::NORMAL, false),
        ("mono", t.mono, 11.0, FontWeight::NORMAL, true),
        (
            "modal_title",
            t.modal_title,
            16.0,
            FontWeight::SEMIBOLD,
            false,
        ),
        (
            "dialog_title",
            t.dialog_title,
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
    assert_eq!(t.body.family(), "Inter");
    assert_eq!(t.mono.family(), "JetBrains Mono");
}

#[test]
fn spacing_and_radii_tokens() {
    let s = Space::standard();
    assert_eq!(
        [s.xs, s.sm, s.md, s.lg, s.xl, s.xxl, s.xxxl],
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
    let r = Radius::standard();
    assert_eq!(
        [r.xs, r.sm, r.md, r.lg, r.xl, r.dialog, r.modal],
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

#[test]
fn elevation_and_scrim_tokens() {
    let dark = Elevation::of(Mode::Dark);
    assert_eq!(dark.line_width, px(1.0));
    assert!(dark.flat.is_empty(), "flat has a line and no shadow");

    assert_eq!(dark.floating.len(), 1);
    let f = &dark.floating[0];
    assert_eq!(
        (f.offset.x, f.offset.y, f.blur_radius),
        (px(0.0), px(12.0), px(32.0))
    );
    assert!((f.color.a - 0.5).abs() < 1e-4 && f.color.l == 0.0);

    assert_eq!(dark.modal.len(), 2);
    let (a, b) = (&dark.modal[0], &dark.modal[1]);
    assert_eq!((a.offset.y, a.blur_radius), (px(24.0), px(64.0)));
    assert!((a.color.a - 0.55).abs() < 1e-4);
    assert_eq!((b.offset.y, b.blur_radius), (px(2.0), px(8.0)));
    assert!((b.color.a - 0.35).abs() < 1e-4);

    let light = Elevation::of(Mode::Light);
    assert_eq!(
        (light.modal[0].offset.y, light.modal[0].blur_radius),
        (px(18.0), px(48.0))
    );
    assert_eq!(
        (light.modal[1].offset.y, light.modal[1].blur_radius),
        (px(2.0), px(6.0))
    );
    assert_eq!(hex(light.modal[0].color), "#10141C");

    assert!(
        (Palette::dark().scrim.a - 0.66).abs() < 0.005,
        "scrim is 66% in dark"
    );
}

#[test]
fn motion_token_is_140ms_ease_out() {
    let m = Motion::standard();
    assert_eq!(m.duration, Duration::from_millis(140));
    assert_eq!(m.easing, Easing::EaseOut);
    assert!(!m.progress_eased, "progress bars update without easing");
    assert!(m.easing.apply(0.0).abs() < 1e-3);
    assert!((m.easing.apply(1.0) - 1.0).abs() < 1e-3);
    // ease-out is fast at the start: past the linear value at the midpoint.
    assert!(m.easing.apply(0.5) > 0.6);
    assert!(m.easing.apply(0.25) < m.easing.apply(0.75));
}
