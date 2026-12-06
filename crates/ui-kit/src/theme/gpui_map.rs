//! Installs the tokens: registers the bundled fonts and maps the palette onto
//! gpui-component's `ThemeColor`, so wrapped components draw in the palette.

use gpui_kit::component::{Theme as ComponentTheme, ThemeMode};
use gpui_kit::{App, Global, Hsla};

use super::{MONO_FAMILY, Mode, Palette, TEXT_FAMILY, Tokens};

/// The face gpui-component falls back to when the bundled fonts are missing.
const SYSTEM_FACE: &str = ".SystemUIFont";

/// The font files the kit embeds.
static FONTS: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
];

/// The fonts the kit embeds and registers with gpui.
pub struct BundledFonts;

impl BundledFonts {
    /// The embedded font files: Inter regular, medium and semibold, then JetBrains
    /// Mono regular.
    pub fn files() -> &'static [&'static [u8]] {
        &FONTS
    }

    /// Whether `Theme::install` registered the bundled fonts; `false` before it and when
    /// registration failed, in which case the system face is used.
    pub fn are_registered(cx: &App) -> bool {
        cx.try_global::<FontsRegistered>()
            .is_some_and(|flag| flag.0)
    }

    /// Registers the bundled fonts; on failure the system face stays in use.
    fn register(cx: &mut App) {
        let fonts = FONTS.iter().map(|bytes| (*bytes).into()).collect();
        let registered = cx.text_system().add_fonts(fonts).is_ok();
        cx.set_global(FontsRegistered(registered));
    }
}

/// Whether the bundled fonts registered; read by `Theme::set_mode` to pick the families.
struct FontsRegistered(bool);

impl Global for FontsRegistered {}

/// Installs the kit's theme into gpui and gpui-component.
pub struct Theme;

impl Theme {
    /// Initialises the kit: gpui-component, the bundled fonts and the theme.
    ///
    /// Call it once at start-up, before any window opens.
    pub fn install(cx: &mut App, mode: Mode) {
        gpui_kit::init(cx);
        BundledFonts::register(cx);
        Self::set_mode(cx, mode);
    }

    /// Switches every window to the other variant: replaces the tokens, maps them
    /// onto gpui-component's theme and refreshes the windows.
    pub fn set_mode(cx: &mut App, mode: Mode) {
        let tokens = Tokens::new(mode);
        let fonts = BundledFonts::are_registered(cx);
        cx.set_global(tokens.clone());

        let component_mode = match mode {
            Mode::Dark => ThemeMode::Dark,
            Mode::Light => ThemeMode::Light,
        };
        // Loading a mode replaces the colours, so the mapping is a second edit.
        ComponentTheme::change(component_mode, None, cx);
        ComponentTheme::update(cx, |theme| {
            ComponentColors::apply(theme, &tokens.palette);
            let (text, mono) = if fonts {
                (TEXT_FAMILY, MONO_FAMILY)
            } else {
                (SYSTEM_FACE, SYSTEM_FACE)
            };
            theme.font_family = text.into();
            theme.mono_font_family = mono.into();
            theme.font_size = tokens.text.body.size;
            theme.mono_font_size = tokens.text.mono.size;
            theme.radius = tokens.radius.medium;
            theme.radius_lg = tokens.radius.dialog;
            theme.shadow = true;
        });
    }
}

/// The mapping from the palette onto gpui-component's `ThemeColor`.
struct ComponentColors;

impl ComponentColors {
    /// Moves a colour's lightness by `delta`, clamped to the valid range.
    fn shift(color: Hsla, delta: f32) -> Hsla {
        Hsla {
            l: (color.l + delta).clamp(0.0, 1.0),
            ..color
        }
    }

    /// Fills the `ThemeColor` fields the design maps (design.md "Design Tokens").
    fn apply(theme: &mut ComponentTheme, palette: &Palette) {
        let white = Palette::dark().on_fill;
        let colors = &mut theme.colors;
        colors.background = palette.background;
        colors.foreground = palette.text;
        colors.muted = palette.hover;
        colors.muted_foreground = palette.text_secondary;
        colors.border = palette.line;
        colors.input = palette.line;
        colors.ring = palette.accent;
        colors.primary = palette.accent_fill;
        colors.primary_foreground = palette.on_fill;
        colors.primary_hover = Self::shift(palette.accent_fill, 0.06);
        colors.primary_active = Self::shift(palette.accent_fill, -0.06);
        colors.secondary = palette.raised;
        colors.secondary_foreground = palette.text;
        colors.danger = palette.danger_fill;
        colors.danger_foreground = palette.on_fill;
        colors.success = palette.success;
        colors.warning = palette.warning;
        colors.switch = palette.track_off;
        colors.switch_thumb = white;
        colors.slider_bar = palette.accent_fill;
        colors.slider_thumb = white;
        colors.progress_bar = palette.accent;
        colors.skeleton = palette.skeleton;
        colors.selection = palette.accent_soft;
        colors.overlay = palette.scrim;
        colors.popover = palette.tooltip;
        colors.popover_foreground = palette.tooltip_text;
        colors.status_bar = palette.panel;
        colors.status_bar_border = palette.line;
        colors.title_bar = palette.panel;
        colors.title_bar_border = palette.line;
    }
}
