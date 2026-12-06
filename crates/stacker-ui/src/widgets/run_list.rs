//! `RunList`: one row per group of the batch, with its status chip, the phase
//! track, the detail of the current state and Show in folder (SCRW-03, Wizard
//! AC 11, 12, 18).

use crate::dispatch::{Dispatch, Images, ToneMap};
use gpui_kit::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, px,
};
use stacker_core::api::{self, CheckSummaryView, Command, RunDetail, RunRowView};
use std::rc::Rc;
use ui_kit::theme::Tone;
use ui_kit::{
    Button, ButtonSize, ButtonVariant, ListRow, PhaseTrack, ProgressBar, ProgressSize, Text,
    TextStyle,
};

/// Builds the extra content drawn under a run row, or `None` for no extra.
type Below = Rc<dyn Fn(&RunRowView) -> Option<AnyElement>>;

/// The rows of a batch. IDs: a row is `("run", group)` (parts per `ListRow`),
/// its phase track `("phases", group)`, its detail `("run-detail", group)`
/// (the bar `("run-progress", group)`), its frame check `("run-check", group)`
/// and its button `("show-in-folder", group)`.
#[derive(IntoElement)]
pub struct RunList {
    rows: Vec<RunRowView>,
    images: Images,
    dispatch: Dispatch,
    below: Option<Below>,
}

impl RunList {
    /// A list of `rows`.
    pub fn new(rows: &[RunRowView], images: Images, dispatch: Dispatch) -> Self {
        Self {
            rows: rows.to_vec(),
            images,
            dispatch,
            below: None,
        }
    }

    /// Draws what `below` returns under each row (the frames-left-out panel).
    pub fn below(mut self, below: impl Fn(&RunRowView) -> Option<AnyElement> + 'static) -> Self {
        self.below = Some(Rc::new(below));
        self
    }
}

impl RunList {
    /// The kit's phase state of the core's.
    fn phase_state(state: api::PhaseState) -> ui_kit::PhaseState {
        match state {
            api::PhaseState::Pending => ui_kit::PhaseState::Pending,
            api::PhaseState::Current => ui_kit::PhaseState::Current,
            api::PhaseState::Done => ui_kit::PhaseState::Done,
            api::PhaseState::Failed => ui_kit::PhaseState::Failed,
        }
    }

    /// The line "Frame check: 2 excluded · 1 suspect".
    pub fn check_summary_text(summary: &CheckSummaryView) -> String {
        let counts = format!("{} · {}", summary.excluded_text, summary.suspect_text);
        match &summary.label {
            Some(label) => format!("{label} {counts}"),
            None => counts,
        }
    }

    /// The detail of `row`: its text, progress, output or failure, then the frame check.
    fn detail(row: &RunRowView) -> AnyElement {
        let group = row.group.0;
        let mut body = div()
            .id(("run-detail", group))
            .flex()
            .flex_col()
            .gap(px(6.0));
        body = match &row.detail {
            RunDetail::Text { text, tone } => body.child(
                Text::new(TextStyle::Caption, text.clone())
                    .tone(ToneMap::of(*tone))
                    .id(("run-text", group)),
            ),
            RunDetail::Progress(progress) => body.child(
                ProgressBar::new(("run-progress", group), progress.fraction)
                    .size(ProgressSize::Small)
                    .label_row(progress.label.clone(), progress.value_text.clone()),
            ),
            RunDetail::Output { path_text } => {
                body.child(Text::mono(path_text.clone()).id(("run-output", group)))
            }
            RunDetail::Failure { reason } => body.child(
                Text::new(TextStyle::Caption, reason.clone())
                    .tone(Tone::Danger)
                    .id(("run-failure", group)),
            ),
        };
        if let Some(summary) = &row.check_summary {
            body = body.child(
                Text::new(TextStyle::Caption, Self::check_summary_text(summary))
                    .tone(Tone::Muted)
                    .id(("run-check", group)),
            );
        }
        body.into_any_element()
    }
}

impl RenderOnce for RunList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut list = div().flex().flex_col();
        for (index, row) in self.rows.iter().enumerate() {
            let group = row.group;
            let mut item = ListRow::new(
                ("run", group.0),
                row.title.clone(),
                row.chip.label.clone(),
                ToneMap::of(row.chip.tone),
            )
            .subtitle(row.frames_text.clone())
            .dimmed(row.dimmed)
            .first(index == 0)
            .track(PhaseTrack::new(
                ("phases", group.0),
                row.phases
                    .iter()
                    .map(|phase| (phase.label.clone(), Self::phase_state(phase.state))),
            ))
            .body(Self::detail(row));
            if let Some(image) = row.thumbnail.and_then(|item| (self.images)(item, cx)) {
                item = item.image(image);
            }
            if let Some(reveal) = &row.reveal {
                let dispatch = self.dispatch.clone();
                item = item.action(
                    Button::new(("show-in-folder", group.0), reveal.label.clone())
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Small)
                        .disabled(!reveal.enabled)
                        .on_click(move |_, window, cx| {
                            dispatch(Command::RevealOutput(group), window, cx)
                        }),
                );
            }
            list = list.child(item);
            if let Some(extra) = self.below.as_ref().and_then(|below| below(row)) {
                list = list.child(extra);
            }
        }
        list
    }
}
