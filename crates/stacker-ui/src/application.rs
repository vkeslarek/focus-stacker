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
    App, AppContext, Context, Div, Entity, FocusHandle, IntoElement, ParentElement, Pixels, Point,
    Render, Styled, Window, div,
};
use stacker_core::api::{
    BatchBarView, BrowserView, Command, Confirmation, GroupId, ItemId, ThemeChoice, WizardView,
};
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use ui_kit::theme::{Mode, Tokens};

/// The root view of the app: owns the core handle and the screen state, and draws the browser with
/// the wizard, confirmation and Preferences modals over it.
pub struct ApplicationShell {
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

impl ApplicationShell {
    /// Opens `start_directory` right away.
    pub fn new(start_directory: &Path, cx: &mut Context<Self>) -> Self {
        let handle = cx.new(CoreHandle::new);
        cx.observe(&handle, |_, _, cx| cx.notify()).detach();
        handle.update(cx, |handle_state, cx| {
            let _ = handle_state.dispatch(Command::OpenFolder(start_directory.to_path_buf()), cx);
        });
        ApplicationShell {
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
        ui_kit::Theme::install(cx, Self::mode(ThemeChoice::Dark));
    }

    /// Switches the theme and redraws every open window.
    pub fn apply_theme(choice: ThemeChoice, cx: &mut App) {
        ui_kit::Theme::set_mode(cx, Self::mode(choice));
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
            handle.update(cx, |handle_state, cx| {
                let _ = handle_state.dispatch(command, cx);
            });
        })
    }

    /// The thumbnail source the screens use: it reads the image of an item through the core handle.
    fn images(&self) -> Images {
        let handle = self.handle.clone();
        Rc::new(move |item, cx: &mut App| {
            handle.update(cx, |handle_state, _| handle_state.image(item))
        })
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

impl ApplicationShell {
    /// The browser screen over `browser`, with its drag and Preferences hooks.
    fn browser_screen(
        &mut self,
        browser: &BrowserView,
        batch: Option<&BatchBarView>,
        dispatch: &Dispatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> BrowserScreen {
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
        BrowserScreen::new(browser, &state, self.images(), dispatch.clone())
            .batch_bar(batch)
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
            })
    }

    /// `root` with the wizard modal over it while a wizard exists and is not minimised.
    fn with_wizard(
        &mut self,
        root: Div,
        wizard: Option<WizardView>,
        dispatch: &Dispatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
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
                root.child(modal)
            }
            Some(_) => root,
            None => {
                self.wizard = None;
                root
            }
        }
    }

    /// `root` with the confirmation dialog over it while the core asks one.
    fn with_confirmation(
        &mut self,
        root: Div,
        confirmation: Option<&Confirmation>,
        dispatch: Dispatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        match confirmation {
            Some(asked) => {
                if !self.confirm_open {
                    self.confirm_open = true;
                    self.cancel_focus.focus(window, cx);
                }
                root.child(ConfirmDialog::new(asked, dispatch).cancel_focus(&self.cancel_focus))
            }
            None => {
                self.confirm_open = false;
                root
            }
        }
    }

    /// `root` with the Preferences modal over it while it is open.
    fn with_preferences(&self, root: Div, cx: &mut Context<Self>) -> Div {
        if !self.preferences_open {
            return root;
        }
        let view = self.handle.update(cx, |core, _| core.preferences().clone());
        let closer = cx.entity().downgrade();
        root.child(
            PreferencesModal::new(&view, move |window, cx| {
                closer
                    .update(cx, |shell, cx| shell.set_preferences(false, window, cx))
                    .ok();
            })
            .focus(&self.preferences_focus),
        )
    }
}

impl Render for ApplicationShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn_mode.set(Tokens::active(cx).mode);
        // A drag that has ended leaves no ghost and no drop hint.
        if !cx.has_active_drag() {
            self.drag = None;
        }
        let dispatch = self.dispatch();
        let (browser, wizard, batch, confirmation) = self.handle.update(cx, |core, _| {
            (
                core.browser().clone(),
                core.wizard().cloned(),
                core.batch_bar().cloned(),
                core.confirmation().cloned(),
            )
        });
        let screen = self.browser_screen(&browser, batch.as_ref(), &dispatch, window, cx);
        let root = div().relative().size_full().child(screen);
        let root = self.with_wizard(root, wizard, &dispatch, window, cx);
        let root = self.with_confirmation(root, confirmation.as_ref(), dispatch, window, cx);
        self.with_preferences(root, cx)
    }
}
