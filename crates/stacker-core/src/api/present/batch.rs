//! The batch bar and the chips of locked groups (Browser AC 11, 13 and the
//! minimized end of a batch).

use super::text::{BatchText, ProcessingText};
use crate::api::shell::Shell;
use crate::api::view::*;
use crate::session::Session;
use crate::stack::batch::{BatchState, GroupRunState};

/// The chip a group's header shows for its run state.
pub(super) fn run_chip(state: &GroupRunState) -> Option<ChipView> {
    let chip = |label: &str, tone| {
        Some(ChipView {
            label: label.to_owned(),
            tone,
        })
    };
    match state {
        GroupRunState::Queued => chip(BatchText::CHIP_QUEUED, Tone::Muted),
        GroupRunState::Aligning => chip(BatchText::CHIP_ALIGNING, Tone::Accent),
        GroupRunState::Checking => chip(BatchText::CHIP_CHECKING, Tone::Accent),
        GroupRunState::Fusing => chip(BatchText::CHIP_FUSING, Tone::Accent),
        GroupRunState::Done { .. } => chip(BatchText::CHIP_STACKED, Tone::Success),
        GroupRunState::Failed { .. } | GroupRunState::Cancelled => None,
    }
}

/// The phase word of a running group, as the bar reads it.
pub(super) fn phase_label(state: &GroupRunState) -> &'static str {
    match state {
        GroupRunState::Queued => BatchText::CHIP_QUEUED,
        GroupRunState::Aligning => BatchText::CHIP_ALIGNING,
        GroupRunState::Checking => BatchText::CHIP_CHECKING,
        GroupRunState::Fusing => BatchText::CHIP_FUSING,
        GroupRunState::Done { .. } => BatchText::CHIP_STACKED,
        GroupRunState::Failed { .. } => ProcessingText::CHIP_FAILED,
        GroupRunState::Cancelled => ProcessingText::CHIP_CANCELLED,
    }
}

/// Mean progress of the groups, a finished group counting 1 (U10).
pub(super) fn batch_fraction(batch: &BatchState) -> f32 {
    if batch.groups.is_empty() {
        return 0.0;
    }
    let sum: f32 = batch
        .groups
        .iter()
        .map(|g| if g.state.is_final() { 1.0 } else { g.progress })
        .sum();
    sum / batch.groups.len() as f32
}

/// The bar between the content and the status bar while the wizard is
/// minimized; `None` otherwise.
pub(in crate::api) fn batch_bar(session: &Session, shell: &Shell) -> Option<BatchBarView> {
    let wizard = session.wizard()?;
    let batch = wizard.batch()?;
    if !shell.wizard_minimized {
        return None;
    }
    let name = |id| {
        wizard
            .groups()
            .iter()
            .find(|g| g.id == id)
            .map_or_else(String::new, |g| g.name.clone())
    };
    let total = batch.groups.len();
    let done = batch
        .groups
        .iter()
        .filter(|g| matches!(g.state, GroupRunState::Done { .. }))
        .count();
    let running = !batch.finished();
    let show = ActionView {
        label: BatchText::SHOW.into(),
        enabled: true,
        tooltip: None,
    };
    let detail = if running {
        // The group that works now, else the next one in the queue.
        let current = batch
            .groups
            .iter()
            .find(|g| !matches!(g.state, GroupRunState::Queued) && !g.state.is_final())
            .or_else(|| batch.groups.iter().find(|g| !g.state.is_final()));
        current.map_or_else(String::new, |g| {
            let count = match g.state {
                GroupRunState::Checking => g.checked.map(|p| (p.done, p.total)),
                _ => None,
            };
            BatchText::batch_detail(&name(g.group), phase_label(&g.state), count)
        })
    } else {
        let cancelled = batch
            .groups
            .iter()
            .filter(|g| matches!(g.state, GroupRunState::Cancelled))
            .count();
        if cancelled > 0 {
            ProcessingText::cancelled_summary(done, cancelled)
        } else {
            ProcessingText::finished_summary(done, total - done)
        }
    };
    Some(BatchBarView {
        title: BatchText::BATCH_TITLE.into(),
        detail,
        fraction: batch_fraction(batch),
        done_text: BatchText::batch_done(done, total),
        running,
        show,
        cancel: running.then(|| ActionView {
            label: BatchText::CANCEL.into(),
            enabled: true,
            tooltip: None,
        }),
    })
}
