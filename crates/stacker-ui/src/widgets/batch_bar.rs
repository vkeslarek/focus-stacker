//! `BatchBar`: the strip docked above the status bar while a batch runs with
//! the wizard minimized (SCRB-03, Browser AC 11 and 13).

use crate::dispatch::Dispatch;
use gpui_kit::{App, IntoElement, RenderOnce, Window};
use stacker_core::api::{BatchBarView, Command};
use ui_kit::{ActivityBar, Button, ButtonVariant};

/// The batch strip. IDs: the bar is `batch-bar` (parts per `ActivityBar`),
/// the buttons `batch-show` and `batch-cancel`.
#[derive(IntoElement)]
pub struct BatchBar {
    view: BatchBarView,
    dispatch: Dispatch,
}

impl BatchBar {
    /// A strip over `view`.
    pub fn new(view: &BatchBarView, dispatch: Dispatch) -> Self {
        Self {
            view: view.clone(),
            dispatch,
        }
    }
}

impl RenderOnce for BatchBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let view = self.view;
        let mut bar = ActivityBar::new("batch-bar", view.title.clone())
            .detail(view.detail.clone())
            .fraction(view.fraction)
            .value(view.done_text.clone())
            .running(view.running);
        let dispatch = self.dispatch.clone();
        bar = bar.action(
            Button::new("batch-show", view.show.label.clone())
                .variant(ButtonVariant::Ghost)
                .disabled(!view.show.enabled)
                .on_click(move |_, window, cx| dispatch(Command::RestoreWizard, window, cx)),
        );
        if let Some(cancel) = &view.cancel {
            let dispatch = self.dispatch;
            bar = bar.action(
                Button::new("batch-cancel", cancel.label.clone())
                    .variant(ButtonVariant::DangerText)
                    .disabled(!cancel.enabled)
                    .on_click(move |_, window, cx| dispatch(Command::CancelBatch, window, cx)),
            );
        }
        bar
    }
}
