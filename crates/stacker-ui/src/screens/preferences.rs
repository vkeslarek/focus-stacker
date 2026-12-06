//! `PreferencesModal`: the empty Preferences dialog (Browser AC 17, AD-016).
//! It has a title and Close; settings are added to the body later.

use gpui_kit::{
    App, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, px,
};
use stacker_core::api::PreferencesView;
use std::rc::Rc;
use ui_kit::{Button, ButtonVariant, Modal, Text, TextStyle};

/// The callback of the Close button.
type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The modal over the content. IDs: the modal is `preferences-dialog` (parts
/// per `Modal`), the title `preferences-title`, the button `preferences-close`.
/// Escape acts as Close while the keyboard is inside the modal: the owner
/// gives it the handle passed to `focus` when the modal opens.
#[derive(IntoElement)]
pub struct PreferencesModal {
    view: PreferencesView,
    on_close: Handler,
    focus: Option<FocusHandle>,
}

impl PreferencesModal {
    /// A modal over `view`; Close and Escape call `on_close`.
    pub fn new(view: &PreferencesView, on_close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            view: view.clone(),
            on_close: Rc::new(on_close),
            focus: None,
        }
    }

    /// The handle the modal tracks, so the owner can give it the keyboard.
    pub fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }
}

impl RenderOnce for PreferencesModal {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (close, escape) = (self.on_close.clone(), self.on_close);
        let title = Text::new(TextStyle::DialogTitle, self.view.title.clone());
        let footer = div().flex().justify_end().w_full().child(
            Button::new("preferences-close", self.view.close.label.clone())
                .variant(ButtonVariant::Secondary)
                .on_click(move |_, window, cx| close(window, cx)),
        );
        let root = div()
            .id("preferences")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    escape(window, cx);
                }
            });
        let root = match &self.focus {
            Some(handle) => root.track_focus(handle),
            None => root,
        };
        root.child(
            Modal::new("preferences-dialog")
                .label(self.view.title)
                .size(px(480.0), Some(px(320.0)))
                .header(title.id("preferences-title"))
                .footer(footer),
        )
    }
}
