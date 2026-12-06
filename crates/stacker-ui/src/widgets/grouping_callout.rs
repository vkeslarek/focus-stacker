//! `GroupingCallout`: the card over the content while a folder is new or
//! being grouped (SCRB-02, Browser AC 3-5).

use crate::dispatch::Dispatch;
use gpui_kit::{App, IntoElement, RenderOnce, Window};
use stacker_core::api::{CalloutView, Command};
use ui_kit::{Button, Callout, IconName};

/// The loading and grouping card. IDs: the card is `callout` (parts per
/// `Callout`), the button `stop-grouping`.
#[derive(IntoElement)]
pub struct GroupingCallout {
    view: CalloutView,
    dispatch: Dispatch,
}

impl GroupingCallout {
    /// A card over `view`.
    pub fn new(view: &CalloutView, dispatch: Dispatch) -> Self {
        Self {
            view: view.clone(),
            dispatch,
        }
    }
}

impl RenderOnce for GroupingCallout {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        match self.view {
            CalloutView::Information { title, body } => {
                Callout::new("callout", IconName::GridAuto, title).body(body)
            }
            CalloutView::Progress {
                title,
                body,
                value_text,
                fraction,
                stop_label,
            } => {
                let dispatch = self.dispatch;
                Callout::new("callout", IconName::Arc, title)
                    .body(body)
                    .progress(fraction, value_text)
                    .action(
                        Button::new("stop-grouping", stop_label).on_click(move |_, window, cx| {
                            dispatch(Command::StopGrouping, window, cx)
                        }),
                    )
            }
        }
    }
}
