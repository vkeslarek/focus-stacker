//! Installs the tokens: registers the bundled fonts and maps the palette onto
//! gpui-component's `ThemeColor`, so wrapped components draw in the palette.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Global, Hsla};

use super::{MONO_FAMILY, Mode, Palette, TEXT_FAMILY, Tokens};

/// The face gpui-component falls back to when the bundled fonts are missing.
const SYSTEM_FACE: &str = ".SystemUIFont";

static FONTS: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
];

/// The embedded font files: Inter regular, medium and semibold, then JetBrains
/// Mono regular.
pub fn bundled_fonts() -> &'static [&'static [u8]] {
    &FONTS
}

/// Whether `init` registered the bundled fonts; `false` before `init` and when
/// registration failed, in which case the system face is used.
pub fn fonts_registered(cx: &App) -> bool {
    cx.try_global::<FontsRegistered>().is_some_and(|f| f.0)
}

/// Whether the bundled fonts registered; read by `set_mode` to pick the families.
struct FontsRegistered(bool);

impl Global for FontsRegistered {}

/// Registers the bundled fonts; on failure the system face stays in use.
fn register_fonts(cx: &mut App) {
    let fonts = FONTS.iter().map(|bytes| (*bytes).into()).collect();
    let registered = cx.text_system().add_fonts(fonts).is_ok();
    cx.set_global(FontsRegistered(registered));
}

/// Moves a colour's lightness by `delta`, clamped to the valid range.
fn shift(color: Hsla, delta: f32) -> Hsla {
    Hsla {
        l: (color.l + delta).clamp(0.0, 1.0),
        ..color
    }
}

/// Initialises the kit: gpui-component, the bundled fonts and the theme.
///
/// Call it once at start-up, before any window opens.
pub fn init(cx: &mut App, mode: Mode) {
    gpui_kit::init(cx);
    register_fonts(cx);
    set_mode(cx, mode);
}

/// Switches every window to the other variant: replaces the tokens, maps them
/// onto gpui-component's theme and refreshes the windows.
pub fn set_mode(cx: &mut App, mode: Mode) {
    let tokens = Tokens::new(mode);
    let fonts = cx.try_global::<FontsRegistered>().is_some_and(|f| f.0);
    cx.set_global(tokens.clone());

    let component_mode = match mode {
        Mode::Dark => ThemeMode::Dark,
        Mode::Light => ThemeMode::Light,
    };
    // Loading a mode replaces the colours, so the mapping is a second edit.
    Theme::change(component_mode, None, cx);
    Theme::update(cx, |theme| {
        map_palette(theme, &tokens.palette);
        let (text, mono) = if fonts {
            (TEXT_FAMILY, MONO_FAMILY)
        } else {
            (SYSTEM_FACE, SYSTEM_FACE)
        };
        theme.font_family = text.into();
        theme.mono_font_family = mono.into();
        theme.font_size = tokens.text.body.size;
        theme.mono_font_size = tokens.text.mono.size;
        theme.radius = tokens.radius.md;
        theme.radius_lg = tokens.radius.dialog;
        theme.shadow = true;
    });
}

/// Fills the `ThemeColor` fields the design maps (design.md "Design Tokens").
fn map_palette(theme: &mut Theme, p: &Palette) {
    let white = Palette::dark().on_fill;
    let c = &mut theme.colors;
    c.background = p.bg;
    c.foreground = p.text;
    c.muted = p.hover;
    c.muted_foreground = p.text_secondary;
    c.border = p.line;
    c.input = p.line;
    c.ring = p.accent;
    c.primary = p.accent_fill;
    c.primary_foreground = p.on_fill;
    c.primary_hover = shift(p.accent_fill, 0.06);
    c.primary_active = shift(p.accent_fill, -0.06);
    c.secondary = p.raised;
    c.secondary_foreground = p.text;
    c.danger = p.danger_fill;
    c.danger_foreground = p.on_fill;
    c.success = p.success;
    c.warning = p.warning;
    c.switch = p.track_off;
    c.switch_thumb = white;
    c.slider_bar = p.accent_fill;
    c.slider_thumb = white;
    c.progress_bar = p.accent;
    c.skeleton = p.skeleton;
    c.selection = p.accent_soft;
    c.overlay = p.scrim;
    c.popover = p.tooltip;
    c.popover_foreground = p.tooltip_text;
    c.status_bar = p.panel;
    c.status_bar_border = p.line;
    c.title_bar = p.panel;
    c.title_bar_border = p.line;
}
