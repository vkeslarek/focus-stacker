//! The Processing step and the frames-left-out panel sentences.

use super::*;
use crate::outlier::{Metric, MetricValue};

/// The sentences of the Processing step and the frames-left-out panel.
pub struct ProcessingText;

impl ProcessingText {
    /// The heading of the Processing step while the batch runs, with the group count.
    pub fn stacking_heading(group_count: usize) -> String {
        format!("Stacking {}", Plural::groups(group_count))
    }

    /// The heading of the Processing step when the batch is over.
    pub const BATCH_FINISHED: &str = "Batch finished";
    /// The heading of the Processing step when the batch was cancelled.
    pub const BATCH_CANCELLED: &str = "Batch cancelled";

    /// "1 of 3 done · Group 2 checking frames".
    pub fn running_summary(done: usize, total: usize, group: &str, phase: &str) -> String {
        format!("{} · {group} {phase}", BatchText::batch_done(done, total))
    }

    /// The summary of a finished batch: how many groups stacked and failed.
    pub fn finished_summary(stacked: usize, failed: usize) -> String {
        format!("{stacked} stacked · {failed} failed")
    }

    /// The summary of a cancelled batch: how many groups stacked and were cancelled.
    pub fn cancelled_summary(stacked: usize, cancelled: usize) -> String {
        format!("{stacked} stacked · {cancelled} cancelled")
    }

    /// The summary while a group is fused again: how many groups stacked and failed, and the group
    /// being fused.
    pub fn refusing_summary(stacked: usize, failed: usize, group: &str) -> String {
        format!("{stacked} stacked · {failed} failed · re-fusing {group}")
    }

    /// The name of the alignment phase.
    pub const PHASE_ALIGN: &str = "Align";
    /// The name of the alignment phase when a re-fuse reuses it.
    pub const PHASE_ALIGN_REUSED: &str = "Align · reused";
    /// The name of the frame check phase.
    pub const PHASE_CHECK: &str = "Check frames";
    /// The name of the fusion phase.
    pub const PHASE_FUSE: &str = "Fuse";

    /// How many frames went into a group, such as `31 frames in`.
    pub fn frames_in(count: usize) -> String {
        format!("{} in", Plural::frames(count))
    }

    /// How many frames of the group were fused, such as `21 of 23 fused`.
    pub fn fused_of(kept: usize, total: usize) -> String {
        format!("{kept} of {total} fused")
    }

    /// The chip of a row whose group is being aligned.
    pub const CHIP_ALIGNING_ROW: &str = "Aligning";
    /// The chip of a row whose group is done.
    pub const CHIP_DONE: &str = "Done";
    /// The chip of a row whose group failed.
    pub const CHIP_FAILED: &str = "Failed";
    /// The chip of a row whose group is fused again.
    pub const CHIP_REFUSING: &str = "Re-fusing";
    /// The chip of a row whose group was cancelled.
    pub const CHIP_CANCELLED: &str = "Cancelled";
    /// The detail of the first group while it waits to start.
    pub const WAITING_TO_START: &str = "Waiting to start";

    /// The label of the progress of the alignment.
    pub const ALIGNING_FRAMES: &str = "Aligning frames";
    /// The label of the progress of the frame check.
    pub const CHECKING_FOR_OUTLIERS: &str = "Checking frames for outliers";
    /// The label of the progress of a re-fuse.
    pub const REFUSING_DETAIL: &str = "Re-fusing with the saved alignment";
    /// The detail of a row whose group was cancelled.
    pub const CANCELLED_ROW: &str = "Cancelled. Nothing was written.";

    /// The label of the progress of the fusion, naming the method.
    pub fn fusing_with(method: &str) -> String {
        format!("Fusing with {method}")
    }

    /// The name of the depth map method inside a sentence.
    pub const METHOD_DEPTH_MAP: &str = "the depth map";
    /// The name of the pyramid method inside a sentence.
    pub const METHOD_PYRAMID: &str = "the pyramid";

    /// How many frames were excluded, such as `2 excluded`.
    pub fn excluded(count: usize) -> String {
        format!("{n} excluded", n = count)
    }

    /// How many frames are suspect, such as `1 suspect`.
    pub fn suspect(count: usize) -> String {
        format!("{n} suspect", n = count)
    }

    /// The label before the counts of the frame check on a running row.
    pub const FRAME_CHECK_LABEL: &str = "Frame check:";

    /// The joined sentence the spec writes. Test-only: the row shows the label and the counts as
    /// separate parts.
    #[cfg(test)]
    pub fn frame_check(excluded: usize, suspect: usize) -> String {
        format!(
            "{} {}",
            Self::FRAME_CHECK_LABEL,
            Self::check_summary(excluded, suspect)
        )
    }

    /// The detail of a group that waits for the group `previous`.
    pub fn waiting_for(previous: &str) -> String {
        format!("Waiting for {previous}")
    }

    /// The label of the button that shows the stacked file.
    pub const SHOW_IN_FOLDER: &str = "Show in folder";
    /// The label of the button that opens the output folder.
    pub const OPEN_OUTPUT_FOLDER: &str = "Open output folder";
    /// The label of the button that minimizes the wizard.
    pub const MINIMIZE: &str = "Minimize";
    /// The footer message while the batch runs.
    pub const LOCKED_FOOTER: &str =
        "Groups in the batch stay locked in the main window until they finish.";

    /// The footer message while `group` is fused again.
    pub fn refusing_footer(group: &str) -> String {
        format!("Re-fusing {group}. You can close; it keeps running in the main window.")
    }

    /// The label of the left-out panel.
    pub const FRAMES_LEFT_OUT: &str = "Frames left out";
    /// The badge of an excluded frame.
    pub const BADGE_EXCLUDED: &str = "Excluded";
    /// The badge of a suspect frame.
    pub const BADGE_SUSPECT: &str = "Suspect";
    /// The warning of a suspect frame that is used in the fusion.
    pub const SUSPECT_WARNING: &str = "Used in the fusion. Check this area in the result.";
    /// The label of a switch that is on: the frame is used.
    pub const SWITCH_USED: &str = "Used";
    /// The label of a switch that is off: the frame is left out.
    pub const SWITCH_LEFT_OUT: &str = "Left out";
    /// The label of the button that fuses the group again.
    pub const REFUSE_GROUP: &str = "Re-fuse group";
    /// The label of that button while the re-fuse runs.
    pub const REFUSING_BUTTON: &str = "Re-fusing…";

    /// The deciding metrics of a frame in mono: "scene match 0.41 · local motion 7.2% of area".
    pub fn metrics_line(deciding: &[MetricValue]) -> String {
        let one = |metric: &MetricValue| {
            let measured = metric.value;
            let value = match metric.metric {
                Metric::Inliers => format!("{v:.0}", v = measured),
                Metric::InlierRatio
                | Metric::Zncc
                | Metric::GradientOrientation
                | Metric::PerspectiveGain => format!("{v:.2}", v = measured),
                Metric::InlierRmse | Metric::TileMedianResidual => {
                    format!("{v:.1} px", v = measured)
                }
                Metric::InlierCoverage => format!("{v:.0} cells", v = measured),
                Metric::Scale => format!("×{v:.3}", v = measured),
                Metric::Rotation => format!("{v:.1}°", v = measured),
                Metric::Translation => format!("{:.1}% of diagonal", measured * 100.0),
                Metric::TileOutlierFraction | Metric::TileCoherentCluster => {
                    format!("{:.1}% of area", measured * 100.0)
                }
                Metric::AlignmentFailed => return metric.metric.short_label().to_owned(),
            };
            format!("{} {value}", metric.metric.short_label())
        };
        deciding.iter().map(one).collect::<Vec<_>>().join(" · ")
    }

    /// The counts of the frame check joined, such as `2 excluded · 1 suspect`.
    #[cfg(test)]
    pub fn check_summary(excluded: usize, suspect: usize) -> String {
        format!("{excluded} excluded · {suspect} suspect")
    }

    /// The label of a frame by its number, such as `Frame #18`.
    pub fn frame_number(number: usize) -> String {
        format!("Frame #{n:02}", n = number)
    }

    /// The note under the list; `changed` once a switch differs from its start.
    pub fn refuse_note(output_file: &str, changed: bool) -> String {
        let note = format!(
            "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites {output_file}."
        );
        if changed {
            format!("Changes ready. {note}")
        } else {
            note
        }
    }

    /// The note under the left-out list while the group is fused again.
    pub fn refusing_note(output_file: &str) -> String {
        format!(
            "Re-fusing with the saved alignment. {output_file} is replaced when it finishes; the other groups are untouched."
        )
    }
}
