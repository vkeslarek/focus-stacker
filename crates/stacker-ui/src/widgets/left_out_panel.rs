//! `LeftOutPanel`: the "Frames left out" disclosure under a done row, with
//! one review row per frame, the note and Re-fuse group (SCRW-03, Wizard AC
//! 16, 17).

use crate::dispatch::{Dispatch, Images, ToneMap};
use gpui_kit::{App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, div, px};
use stacker_core::api::{Command, GroupId, LeftOutView};
use ui_kit::theme::{Tokens, Tone};
use ui_kit::{
    Button, ButtonSize, ButtonVariant, Disclosure, Icon, IconName, ReviewRow, Text, TextStyle,
};

/// The panel of one group. IDs: the header is `("left-out", group)` (its panel
/// `(("left-out", group), "body")`), its counts `(("left-out", group), "summary")`,
/// a row is `("left-out-row", item)` (parts per `ReviewRow`), the note
/// `("left-out-note", group)` and the button `("refuse", group)`.
#[derive(IntoElement)]
pub struct LeftOutPanel {
    group: GroupId,
    view: LeftOutView,
    images: Images,
    dispatch: Dispatch,
}

impl LeftOutPanel {
    /// A panel over `view` for `group`.
    pub fn new(group: GroupId, view: &LeftOutView, images: Images, dispatch: Dispatch) -> Self {
        Self {
            group,
            view: view.clone(),
            images,
            dispatch,
        }
    }
}

impl LeftOutPanel {
    /// One review row per frame, each with its toggle.
    fn review_rows(&self, cx: &mut App) -> gpui_kit::Div {
        let (group, dispatch) = (self.group, &self.dispatch);
        let mut body = div().flex().flex_col();
        for (index, row) in self.view.rows.iter().enumerate() {
            let item = row.item;
            let mut review = ReviewRow::new(
                ("left-out-row", item.0),
                row.name.clone(),
                row.badge.label.clone(),
                ToneMap::of(row.badge.tone),
            )
            .subtitle(row.index_label.clone())
            .reason(row.reason.clone())
            .detail(row.metrics_text.clone())
            .toggle_label(row.toggle_label.clone(), row.changed)
            .on(row.used)
            .disabled(!row.enabled)
            .first(index == 0);
            if let Some(warning) = &row.warning {
                review = review.warning(warning.clone());
            }
            if let Some(image) = (self.images)(item, cx) {
                review = review.thumbnail(image);
            }
            let dispatch = dispatch.clone();
            body = body.child(review.on_toggle(move |used, _, window, cx| {
                dispatch(Command::SetFrameUsed { group, item, used }, window, cx)
            }));
        }
        body
    }

    /// The footer: the note on the left, Re-fuse group on the right.
    fn footer(&self, cx: &App) -> gpui_kit::Div {
        let palette = Tokens::active(cx).palette;
        let (group, view) = (self.group, &self.view);
        let refuse = {
            let dispatch = self.dispatch.clone();
            Button::new(("refuse", group.0), view.refuse.label.clone())
                .variant(ButtonVariant::Primary)
                .size(ButtonSize::Small)
                .disabled(!view.refuse.enabled)
                .on_click(move |_, window, cx| dispatch(Command::Refuse(group), window, cx))
        };
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Icon::new(IconName::AlertCircle)
                            .size(px(14.0))
                            .color(palette.text_tertiary),
                    )
                    .child(
                        Text::new(TextStyle::Caption, view.note.clone())
                            .tone(Tone::Muted)
                            .id(("left-out-note", group.0)),
                    ),
            )
            .child(div().flex_none().child(refuse))
    }
}

impl RenderOnce for LeftOutPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let body = self.review_rows(cx);
        let footer = self.footer(cx);
        let (group, view, dispatch) = (self.group, self.view, self.dispatch);
        let summary = format!(
            "{} · {}",
            view.summary.excluded_text, view.summary.suspect_text
        );
        Disclosure::new(("left-out", group.0), view.label.clone())
            .expanded(view.expanded)
            .trailing(
                Text::new(TextStyle::Caption, summary)
                    .tone(Tone::Muted)
                    .id((gpui_kit::ElementId::from(("left-out", group.0)), "summary")),
            )
            .body(body)
            .footer(footer)
            .on_toggle(move |_, _, window, cx| dispatch(Command::ToggleLeftOut(group), window, cx))
    }
}
