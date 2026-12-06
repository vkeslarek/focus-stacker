//! The batch bar and the chips of locked groups (Browser AC 11, 13 and the
//! minimized end of a batch).

use super::text::{BatchText, ProcessingText};
use crate::api::shell::Shell;
use crate::api::view::*;
use crate::session::Session;
use crate::stack::batch::{BatchState, GroupRunState};
use crate::wizard::Wizard;

/// Builds the batch bar and the chips and phase words of groups in a batch.
pub struct BatchPresenter;

impl BatchPresenter {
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
            .map(|group| {
                if group.state.is_final() {
                    1.0
                } else {
                    group.progress
                }
            })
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
        let total = batch.groups.len();
        let done = batch
            .groups
            .iter()
            .filter(|group| matches!(group.state, GroupRunState::Done { .. }))
            .count();
        let running = !batch.finished();
        let show = ActionView {
            label: BatchText::SHOW.into(),
            enabled: true,
            tooltip: None,
        };
        let detail = Self::bar_detail(wizard, batch, running, done, total);
        Some(BatchBarView {
            title: BatchText::BATCH_TITLE.into(),
            detail,
            fraction: Self::batch_fraction(batch),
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

    /// The bar's detail line: the group that works now while the batch runs, else the closing summary.
    fn bar_detail(
        wizard: &Wizard,
        batch: &BatchState,
        running: bool,
        done: usize,
        total: usize,
    ) -> String {
        let name = |id| {
            wizard
                .groups()
                .iter()
                .find(|group| group.id == id)
                .map_or_else(String::new, |group| group.name.clone())
        };
        if running {
            // The group that works now, else the next one in the queue.
            let current = batch
                .groups
                .iter()
                .find(|run| !matches!(run.state, GroupRunState::Queued) && !run.state.is_final())
                .or_else(|| batch.groups.iter().find(|run| !run.state.is_final()));
            current.map_or_else(String::new, |run| {
                let count = match run.state {
                    GroupRunState::Checking => {
                        run.checked.map(|progress| (progress.done, progress.total))
                    }
                    _ => None,
                };
                BatchText::batch_detail(&name(run.group), Self::phase_label(&run.state), count)
            })
        } else {
            let cancelled = batch
                .groups
                .iter()
                .filter(|run| matches!(run.state, GroupRunState::Cancelled))
                .count();
            if cancelled > 0 {
                ProcessingText::cancelled_summary(done, cancelled)
            } else {
                ProcessingText::finished_summary(done, total - done)
            }
        }
    }
}
