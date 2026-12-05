//! `ConfirmDialog`: the screen-level use of the kit `Dialog` over the core's
//! `Confirmation` (Regroup and leaving the folder during a batch; Browser AC
//! 9, 10, 14, 15). Escape is the safe choice: it dismisses.

use crate::dispatch::Dispatch;
use gpui_kit::{App, FocusHandle, IntoElement, RenderOnce, Window};
use stacker_core::api::{Command, ConfirmKind, Confirmation};
use ui_kit::theme::Tone;
use ui_kit::{Dialog, IconName};

/// The dialog over the content. IDs: the dialog is `confirm-dialog`, its
/// buttons `(confirm-dialog, "cancel")` and `(confirm-dialog, "confirm")`.
///
/// The owner moves the keyboard to Cancel when the dialog opens: pass the
/// handle with `cancel_focus` and call `focus` on it.
#[derive(IntoElement)]
pub struct ConfirmDialog {
    view: Confirmation,
    dispatch: Dispatch,
    cancel_handle: Option<FocusHandle>,
}

impl ConfirmDialog {
    /// A dialog over `view`: Cancel sends `Dismiss`, the other button `Confirm`.
    pub fn new(view: &Confirmation, dispatch: Dispatch) -> Self {
        Self {
            view: view.clone(),
            dispatch,
            cancel_handle: None,
        }
    }

    /// The handle the Cancel button takes, so the owner can focus it.
    pub fn cancel_focus(mut self, handle: &FocusHandle) -> Self {
        self.cancel_handle = Some(handle.clone());
        self
    }
}

impl RenderOnce for ConfirmDialog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let view = self.view;
        let (icon, tone) = match view.kind {
            ConfirmKind::Regroup => (IconName::GridAuto, Tone::Warning),
            ConfirmKind::LeaveDuringBatch => (IconName::AlertTriangle, Tone::Warning),
        };
        let (cancel, confirm) = (self.dispatch.clone(), self.dispatch);
        let mut dialog = Dialog::new("confirm-dialog", view.title, view.body)
            .icon(icon, tone)
            .labels(view.cancel_label, view.confirm_label)
            .destructive(view.destructive)
            .on_cancel(move |window, cx| cancel(Command::Dismiss, window, cx))
            .on_confirm(move |window, cx| confirm(Command::Confirm, window, cx));
        if let Some(handle) = &self.cancel_handle {
            dialog = dialog.cancel_handle(handle);
        }
        dialog
    }
}
