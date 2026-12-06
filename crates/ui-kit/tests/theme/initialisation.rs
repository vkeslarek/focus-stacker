//! DS AC 7: `init` registers the bundled fonts and maps the tokens onto
//! gpui-component's `ThemeColor`; `set_mode` redraws in the other variant.

use gpui_kit::TestAppContext;
use gpui_kit::component::ActiveTheme;
use ui_kit::theme::{MONO_FAMILY, Mode, Palette, TEXT_FAMILY, Tokens};

/// The bundled font files.
struct FontFile;

impl FontFile {
    /// Whether the font's name table carries `family`, as ASCII or UTF-16BE.
    fn names_family(font: &[u8], family: &str) -> bool {
        let utf16: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let has = |needle: &[u8]| font.windows(needle.len()).any(|window| window == needle);
        has(family.as_bytes()) || has(&utf16)
    }
}

/// `Theme::install` registers the four bundled fonts and maps the tokens onto the component theme colours;
/// `Theme::set_mode` redraws in the other variant.
#[gpui_kit::test]
fn initialisation_registers_fonts_and_maps_theme_color(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    cx.update(|cx| {
        // The headless platform's text system is a no-op, so registration is
        // proven by the success flag and by what the embedded files are.
        assert!(
            ui_kit::theme::BundledFonts::are_registered(cx),
            "the bundled fonts registered"
        );
        let fonts = ui_kit::theme::BundledFonts::files();
        assert_eq!(fonts.len(), 4);
        for font in fonts {
            assert!(font.starts_with(&[0, 1, 0, 0]), "a TrueType file");
        }
        assert!(
            FontFile::names_family(fonts[0], TEXT_FAMILY),
            "Inter regular"
        );
        assert!(
            FontFile::names_family(fonts[1], TEXT_FAMILY),
            "Inter medium"
        );
        assert!(
            FontFile::names_family(fonts[2], TEXT_FAMILY),
            "Inter semibold"
        );
        assert!(
            FontFile::names_family(fonts[3], MONO_FAMILY),
            "JetBrains Mono regular"
        );

        let palette = Palette::dark();
        assert_eq!(Tokens::active(cx).mode, Mode::Dark, "the app starts dark");
        let theme = cx.theme();
        assert_eq!(theme.font_family.as_ref(), TEXT_FAMILY);
        assert_eq!(theme.mono_font_family.as_ref(), MONO_FAMILY);
        assert_eq!(theme.background, palette.background);
        assert_eq!(theme.foreground, palette.text);
        assert_eq!(theme.border, palette.line);
        assert_eq!(theme.ring, palette.accent);
        assert_eq!(theme.primary, palette.accent_fill);
        assert_eq!(theme.primary_foreground, palette.on_fill);
        assert_eq!(theme.secondary, palette.raised);
        assert_eq!(theme.danger, palette.danger_fill);
        assert_eq!(theme.switch, palette.track_off);
        assert_eq!(theme.progress_bar, palette.accent);
        assert_eq!(theme.skeleton, palette.skeleton);
        assert_eq!(theme.overlay, palette.scrim);
        assert_eq!(theme.popover, palette.tooltip);
        assert_eq!(theme.status_bar, palette.panel);
        assert_eq!(theme.title_bar_border, palette.line);
    });

    // DS AC 8: switching the mode redraws in the other variant.
    cx.update(|cx| ui_kit::Theme::set_mode(cx, Mode::Light));
    cx.update(|cx| {
        let palette = Palette::light();
        assert_eq!(Tokens::active(cx).mode, Mode::Light);
        assert_eq!(cx.theme().background, palette.background);
        assert_eq!(cx.theme().primary, palette.accent_fill);
        assert_eq!(cx.theme().skeleton, palette.skeleton);
    });
}
