//! The application shell: installs the design-system theme at start and keeps
//! every window in the variant the core's `SetTheme` command names. The old
//! views stay mounted inside it until the new screens replace them.

use crate::core_handle::CoreHandle;
use crate::views::app::AppView;
use gpui_kit::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div,
};
use stacker_core::api::ThemeChoice;
use std::cell::Cell;
use std::path::Path;
use ui_kit::theme::{ActiveTokens, Mode};

/// The kit's variant of the core's theme choice.
pub fn mode(choice: ThemeChoice) -> Mode {
    match choice {
        ThemeChoice::Dark => Mode::Dark,
        ThemeChoice::Light => Mode::Light,
    }
}

/// Initialises the kit (fonts, tokens, theme) in the dark variant. Call it
/// once at start-up, before any window opens.
pub fn install(cx: &mut App) {
    ui_kit::init(cx, mode(ThemeChoice::Dark));
}

/// Switches the theme and redraws every open window.
pub fn apply_theme(choice: ThemeChoice, cx: &mut App) {
    ui_kit::set_mode(cx, mode(choice));
}

pub struct AppShell {
    handle: Entity<CoreHandle>,
    content: Entity<AppView>,
    /// The variant of the last frame this shell drew.
    drawn_mode: Cell<Mode>,
}

impl AppShell {
    /// Opens `start_dir` right away in the old browser view.
    pub fn new(start_dir: &Path, cx: &mut Context<Self>) -> Self {
        let handle = cx.new(CoreHandle::new);
        let content = cx.new(|cx| AppView::new(start_dir, cx));
        AppShell {
            handle,
            content,
            drawn_mode: Cell::new(Mode::Dark),
        }
    }

    /// The handle through which theme commands reach the core.
    pub fn handle(&self) -> &Entity<CoreHandle> {
        &self.handle
    }

    /// The variant this shell drew last.
    pub fn drawn_mode(&self) -> Mode {
        self.drawn_mode.get()
    }
}

impl Render for AppShell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn_mode.set(cx.tokens().mode);
        div().size_full().child(self.content.clone())
    }
}
