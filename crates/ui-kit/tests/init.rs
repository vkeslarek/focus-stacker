//! DS AC 7: `init` registers the bundled fonts and maps the tokens onto
//! gpui-component's `ThemeColor`; `set_mode` redraws in the other variant.

use gpui_kit::TestAppContext;
use gpui_kit::component::ActiveTheme;
use ui_kit::theme::{ActiveTokens, MONO_FAMILY, Mode, Palette, TEXT_FAMILY};

/// Whether the font's name table carries `family`, as ASCII or UTF-16BE.
fn names_family(font: &[u8], family: &str) -> bool {
    let utf16: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let has = |needle: &[u8]| font.windows(needle.len()).any(|w| w == needle);
    has(family.as_bytes()) || has(&utf16)
}

#[gpui_kit::test]
fn init_registers_fonts_and_maps_theme_color(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    cx.update(|cx| {
        // The headless platform's text system is a no-op, so registration is
        // proven by the success flag and by what the embedded files are.
        assert!(
            ui_kit::theme::fonts_registered(cx),
            "the bundled fonts registered"
        );
        let fonts = ui_kit::theme::bundled_fonts();
        assert_eq!(fonts.len(), 4);
        for font in fonts {
            assert!(font.starts_with(&[0, 1, 0, 0]), "a TrueType file");
        }
        assert!(names_family(fonts[0], TEXT_FAMILY), "Inter regular");
        assert!(names_family(fonts[1], TEXT_FAMILY), "Inter medium");
        assert!(names_family(fonts[2], TEXT_FAMILY), "Inter semibold");
        assert!(
            names_family(fonts[3], MONO_FAMILY),
            "JetBrains Mono regular"
        );

        let p = Palette::dark();
        assert_eq!(cx.tokens().mode, Mode::Dark, "the app starts dark");
        let t = cx.theme();
        assert_eq!(t.font_family.as_ref(), TEXT_FAMILY);
        assert_eq!(t.mono_font_family.as_ref(), MONO_FAMILY);
        assert_eq!(t.background, p.bg);
        assert_eq!(t.foreground, p.text);
        assert_eq!(t.border, p.line);
        assert_eq!(t.ring, p.accent);
        assert_eq!(t.primary, p.accent_fill);
        assert_eq!(t.primary_foreground, p.on_fill);
        assert_eq!(t.secondary, p.raised);
        assert_eq!(t.danger, p.danger_fill);
        assert_eq!(t.switch, p.track_off);
        assert_eq!(t.progress_bar, p.accent);
        assert_eq!(t.skeleton, p.skeleton);
        assert_eq!(t.overlay, p.scrim);
        assert_eq!(t.popover, p.tooltip);
        assert_eq!(t.status_bar, p.panel);
        assert_eq!(t.title_bar_border, p.line);
    });

    // DS AC 8: switching the mode redraws in the other variant.
    cx.update(|cx| ui_kit::set_mode(cx, Mode::Light));
    cx.update(|cx| {
        let p = Palette::light();
        assert_eq!(cx.tokens().mode, Mode::Light);
        assert_eq!(cx.theme().background, p.bg);
        assert_eq!(cx.theme().primary, p.accent_fill);
        assert_eq!(cx.theme().skeleton, p.skeleton);
    });
}
