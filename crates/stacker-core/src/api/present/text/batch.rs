//! The batch-bar sentences and the status chips.

use super::*;

/// The sentences and chips of the batch bar.
pub struct BatchText;

impl BatchText {
    pub const BATCH_TITLE: &str = "Focus stacking";
    pub const SHOW: &str = "Show";
    pub const CANCEL: &str = "Cancel";

    /// "Group 2 · Checking frames…" with the count "14 / 31" after it.
    pub fn batch_detail(group: &str, phase: &str, progress: Option<(usize, usize)>) -> String {
        match progress {
            Some((done, total)) => {
                format!("{group} · {phase}… {}", BrowserText::counter(done, total))
            }
            None => format!("{group} · {phase}…"),
        }
    }

    pub fn batch_done(done: usize, total: usize) -> String {
        format!("{done} of {total} done")
    }

    pub const CHIP_STACKED: &str = "Stacked";
    pub const CHIP_ALIGNING: &str = "Aligning";
    pub const CHIP_CHECKING: &str = "Checking frames";
    pub const CHIP_FUSING: &str = "Fusing";
    pub const CHIP_QUEUED: &str = "Queued";
}
