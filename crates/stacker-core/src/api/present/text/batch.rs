//! The batch-bar sentences and the status chips.

use super::*;

/// The sentences and chips of the batch bar.
pub struct BatchText;

impl BatchText {
    /// The heading of the batch bar.
    pub const BATCH_TITLE: &str = "Focus stacking";
    /// The label of the button that shows the wizard again.
    pub const SHOW: &str = "Show";
    /// The label of the button that cancels the batch.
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

    /// How many groups are done, such as `1 of 3 done`.
    pub fn batch_done(done: usize, total: usize) -> String {
        format!("{done} of {total} done")
    }

    /// The chip of a group that was stacked.
    pub const CHIP_STACKED: &str = "Stacked";
    /// The chip of a group that is being aligned.
    pub const CHIP_ALIGNING: &str = "Aligning";
    /// The chip of a group whose frames are being checked.
    pub const CHIP_CHECKING: &str = "Checking frames";
    /// The chip of a group that is being fused.
    pub const CHIP_FUSING: &str = "Fusing";
    /// The chip of a group that waits for its turn.
    pub const CHIP_QUEUED: &str = "Queued";
}
