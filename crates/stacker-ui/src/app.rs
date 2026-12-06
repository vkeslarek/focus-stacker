//! The application shell: installs the design-system theme at start, keeps
//! every window in the variant the core's `SetTheme` command names, owns the
//! `CoreHandle` and mounts the screens over it: the browser, and the dialogs
//! the core asks for.

use crate::core_handle::CoreHandle;
use crate::dispatch::{Dispatch, Images};
use crate::screens::{
    BrowserScreen, BrowserState, ConfirmDialog, DragState, PreferencesModal, StackingWizard,
};
use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, IntoElement, ParentElement, Pixels, Point,
    Render, Styled, Window, div,
};
use stacker_core::api::{Command, GroupId, ItemId, ThemeChoice};
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use ui_kit::theme::{Mode, Tokens};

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
    ui_kit::Theme::install(cx, mode(ThemeChoice::Dark));
}

/// Switches the theme and redraws every open window.
pub fn apply_theme(choice: ThemeChoice, cx: &mut App) {
    ui_kit::Theme::set_mode(cx, mode(choice));
}

pub struct AppShell {
    handle: Entity<CoreHandle>,
    browser: Option<BrowserState>,
    /// The wizard modal, kept while a wizard exists so minimizing keeps its state.
    wizard: Option<Entity<StackingWizard>>,
    /// The drag in progress, while the pointer is over a group that takes it.
    drag: Option<DragState>,
    /// Takes the keyboard when a confirmation opens: Cancel is the safe choice.
    cancel_focus: FocusHandle,
    confirm_open: bool,
    /// The Preferences modal is open (a shell state, not the core's).
    preferences_open: bool,
    /// Takes the keyboard when Preferences opens, so Escape reaches it.
    preferences_focus: FocusHandle,
    /// The variant of the last frame this shell drew.
    drawn_mode: Cell<Mode>,
}

impl AppShell {
    /// Opens `start_dir` right away.
    pub fn new(start_dir: &Path, cx: &mut Context<Self>) -> Self {
        let handle = cx.new(CoreHandle::new);
        cx.observe(&handle, |_, _, cx| cx.notify()).detach();
        handle.update(cx, |h, cx| {
            let _ = h.dispatch(Command::OpenFolder(start_dir.to_path_buf()), cx);
        });
        AppShell {
            handle,
            browser: None,
            wizard: None,
            drag: None,
            cancel_focus: cx.focus_handle(),
            confirm_open: false,
            preferences_open: false,
            preferences_focus: cx.focus_handle(),
            drawn_mode: Cell::new(Mode::Dark),
        }
    }

    /// The handle through which commands reach the core.
    pub fn handle(&self) -> &Entity<CoreHandle> {
        &self.handle
    }

    /// The variant this shell drew last.
    pub fn drawn_mode(&self) -> Mode {
        self.drawn_mode.get()
    }

    /// Sends commands to the core; a refused one changes nothing.
    fn dispatch(&self) -> Dispatch {
        let handle = self.handle.clone();
        Rc::new(move |command, _: &mut Window, cx: &mut App| {
            handle.update(cx, |h, cx| {
                let _ = h.dispatch(command, cx);
            });
        })
    }

    fn images(&self) -> Images {
        let handle = self.handle.clone();
        Rc::new(move |item, cx: &mut App| handle.update(cx, |h, _| h.image(item)))
    }

    /// Opens or closes the Preferences modal; opening gives it the keyboard.
    fn set_preferences(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences_open = open;
        if open {
            self.preferences_focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Records what the core says about dragging `item` over `group`.
    fn hover(
        &mut self,
        item: ItemId,
        group: GroupId,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let preview = self.handle.read(cx).drag_preview(item, group);
        self.drag = Some(DragState {
            preview,
            group,
            position,
        });
        cx.notify();
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn_mode.set(Tokens::active(cx).mode);
        // A drag that has ended leaves no ghost and no drop hint.
        if !cx.has_active_drag() {
            self.drag = None;
        }
        let dispatch = self.dispatch();
        let (browser, wizard, batch, confirmation) = self.handle.update(cx, |h, _| {
            (
                h.browser().clone(),
                h.wizard().cloned(),
                h.batch_bar().cloned(),
                h.confirmation().cloned(),
            )
        });
        let state = match &self.browser {
            Some(state) => state.clone(),
            None => {
                let state = BrowserState::new(&browser.status, dispatch.clone(), window, cx);
                self.browser = Some(state.clone());
                state
            }
        };
        let shell = cx.entity().downgrade();
        let opener = cx.entity().downgrade();
        let screen = BrowserScreen::new(&browser, &state, self.images(), dispatch.clone())
            .batch_bar(batch.as_ref())
            .on_preferences(move |window, cx| {
                opener
                    .update(cx, |shell, cx| shell.set_preferences(true, window, cx))
                    .ok();
            })
            .drag(self.drag.as_ref())
            .on_drag_hover(move |item, group, position, _, cx| {
                shell
                    .update(cx, |shell, cx| shell.hover(item, group, position, cx))
                    .ok();
            });

        let mut root = div().relative().size_full().child(screen);
        match wizard {
            Some(view) if !view.minimized => {
                let modal = match &self.wizard {
                    Some(modal) => modal.clone(),
                    None => {
                        let (images, dispatch) = (self.images(), dispatch.clone());
                        let modal = cx.new(|cx| StackingWizard::new(images, dispatch, cx));
                        self.wizard = Some(modal.clone());
                        modal
                    }
                };
                modal.update(cx, |modal, cx| modal.set_view(&view, window, cx));
                root = root.child(modal);
            }
            Some(_) => {}
            None => self.wizard = None,
        }
        match &confirmation {
            Some(asked) => {
                if !self.confirm_open {
                    self.confirm_open = true;
                    self.cancel_focus.focus(window, cx);
                }
                root = root
                    .child(ConfirmDialog::new(asked, dispatch).cancel_focus(&self.cancel_focus));
            }
            None => self.confirm_open = false,
        }
        if self.preferences_open {
            let view = self.handle.update(cx, |h, _| h.preferences().clone());
            let closer = cx.entity().downgrade();
            root = root.child(
                PreferencesModal::new(&view, move |window, cx| {
                    closer
                        .update(cx, |shell, cx| shell.set_preferences(false, window, cx))
                        .ok();
                })
                .focus(&self.preferences_focus),
            );
        }
        root
    }
}
