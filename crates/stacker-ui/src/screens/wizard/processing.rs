//! `ProcessingStep`: the heading, the summary, the output folder, the batch
//! bar and one row per group (SCRW-03, Wizard AC 11, 14, 15).

use crate::dispatch::{Dispatch, Images, ToneMap};
use crate::widgets::{LeftOutPanel, RunList};
use gpui_kit::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div, px,
};
use stacker_core::api::ProcessingView;
use ui_kit::theme::{Tokens, Tone};
use ui_kit::{Icon, IconName, ProgressBar, Text, TextStyle};

/// The Processing step. IDs: `processing-step`, `processing-heading`,
/// `processing-summary`, `processing-output`, the bar `processing-progress`;
/// the rows keep their own.
#[derive(IntoElement)]
pub struct ProcessingStep {
    view: ProcessingView,
    images: Images,
    dispatch: Dispatch,
}

impl ProcessingStep {
    /// A step over `view`.
    pub fn new(view: &ProcessingView, images: Images, dispatch: Dispatch) -> Self {
        Self {
            view: view.clone(),
            images,
            dispatch,
        }
    }
}

impl RenderOnce for ProcessingStep {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let view = self.view;
        div()
            .id("processing-step")
            .flex()
            .flex_col()
            .gap(px(14.0))
            .p(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        Text::new(TextStyle::Title, view.heading.clone()).id("processing-heading"),
                    )
                    .child(
                        Text::new(TextStyle::Body, view.summary.clone())
                            .tone(Tone::Muted)
                            .id("processing-summary"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Icon::new(IconName::Folder)
                            .size(px(14.0))
                            .color(palette.text_tertiary),
                    )
                    .child(Text::mono(view.output_directory.clone()).id("processing-output")),
            )
            .child(
                ProgressBar::new("processing-progress", view.fraction).tone(ToneMap::of(view.tone)),
            )
            .child({
                let (images, dispatch) = (self.images.clone(), self.dispatch.clone());
                RunList::new(&view.rows, self.images, self.dispatch).below(move |row| {
                    row.left_out.as_ref().map(|left_out| {
                        LeftOutPanel::new(row.group, left_out, images.clone(), dispatch.clone())
                            .into_any_element()
                    })
                })
            })
    }
}
