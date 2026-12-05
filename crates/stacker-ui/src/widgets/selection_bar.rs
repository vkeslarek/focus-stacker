//! `SelectionBar`: the floating bar with the selection count and its actions
//! (SCRB-01, Browser AC 21 and 22).

use crate::dispatch::Dispatch;
use gpui_kit::{App, IntoElement, RenderOnce, Window};
use stacker_core::api::{Command, SelectionView};
use ui_kit::{ActionBar, Button, ButtonVariant, IconButton, IconName};

/// The bar over the content. IDs: the bar is `selection-bar` (its label
/// `(selection-bar, "label")`), the buttons `new-group-from-selection`,
/// `remove-from-group` and `clear-selection`.
#[derive(IntoElement)]
pub struct SelectionBar {
    view: SelectionView,
    dispatch: Dispatch,
}

impl SelectionBar {
    /// A bar over `view`.
    pub fn new(view: &SelectionView, dispatch: Dispatch) -> Self {
        Self {
            view: view.clone(),
            dispatch,
        }
    }
}

impl RenderOnce for SelectionBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let view = self.view;
        let button =
            |id: &'static str, action: &stacker_core::api::ActionView, command: Command| {
                let dispatch = self.dispatch.clone();
                Button::new(id, action.label.clone())
                    .variant(ButtonVariant::Ghost)
                    .disabled(!action.enabled)
                    .on_click(move |_, window, cx| dispatch(command.clone(), window, cx))
            };
        let dispatch = self.dispatch.clone();
        ActionBar::new("selection-bar", view.text.clone())
            .divider()
            .action(button(
                "new-group-from-selection",
                &view.new_group,
                Command::NewGroupFromSelection,
            ))
            .action(button(
                "remove-from-group",
                &view.remove,
                Command::RemoveSelectionFromGroup,
            ))
            .divider()
            .action(
                IconButton::new("clear-selection", IconName::Close, view.clear.label.clone())
                    .disabled(!view.clear.enabled)
                    .on_click(move |_, window, cx| dispatch(Command::ClearSelection, window, cx)),
            )
    }
}
