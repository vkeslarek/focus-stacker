//! The Processing step and the frames-left-out panel sentences.

use super::*;
use crate::outlier::{Metric, MetricValue};

/// The sentences of the Processing step and the frames-left-out panel.
pub struct ProcessingText;

impl ProcessingText {
    pub fn stacking_heading(group_count: usize) -> String {
        format!("Stacking {}", Plural::groups(group_count))
    }

    pub const BATCH_FINISHED: &str = "Batch finished";
    pub const BATCH_CANCELLED: &str = "Batch cancelled";

    /// "1 of 3 done · Group 2 checking frames".
    pub fn running_summary(done: usize, total: usize, group: &str, phase: &str) -> String {
        format!("{} · {group} {phase}", BatchText::batch_done(done, total))
    }

    pub fn finished_summary(stacked: usize, failed: usize) -> String {
        format!("{stacked} stacked · {failed} failed")
    }

    pub fn cancelled_summary(stacked: usize, cancelled: usize) -> String {
        format!("{stacked} stacked · {cancelled} cancelled")
    }

    pub fn refusing_summary(stacked: usize, failed: usize, group: &str) -> String {
        format!("{stacked} stacked · {failed} failed · re-fusing {group}")
    }

    pub const PHASE_ALIGN: &str = "Align";
    pub const PHASE_ALIGN_REUSED: &str = "Align · reused";
    pub const PHASE_CHECK: &str = "Check frames";
    pub const PHASE_FUSE: &str = "Fuse";

    pub fn frames_in(m: usize) -> String {
        format!("{} in", Plural::frames(m))
    }

    pub fn fused_of(kept: usize, total: usize) -> String {
        format!("{kept} of {total} fused")
    }

    pub const CHIP_ALIGNING_ROW: &str = "Aligning";
    pub const CHIP_DONE: &str = "Done";
    pub const CHIP_FAILED: &str = "Failed";
    pub const CHIP_REFUSING: &str = "Re-fusing";
    pub const CHIP_CANCELLED: &str = "Cancelled";
    pub const WAITING_TO_START: &str = "Waiting to start";

    pub const ALIGNING_FRAMES: &str = "Aligning frames";
    pub const CHECKING_FOR_OUTLIERS: &str = "Checking frames for outliers";
    pub const REFUSING_DETAIL: &str = "Re-fusing with the saved alignment";
    pub const CANCELLED_ROW: &str = "Cancelled. Nothing was written.";

    pub fn fusing_with(method: &str) -> String {
        format!("Fusing with {method}")
    }

    pub const METHOD_DEPTH_MAP: &str = "the depth map";
    pub const METHOD_PYRAMID: &str = "the pyramid";

    pub fn excluded(n: usize) -> String {
        format!("{n} excluded")
    }

    pub fn suspect(n: usize) -> String {
        format!("{n} suspect")
    }

    pub const FRAME_CHECK_LABEL: &str = "Frame check:";

    /// The joined sentence the spec writes. Test-only: the row shows the label and the counts as separate parts.
    #[cfg(test)]
    pub fn frame_check(excluded: usize, suspect: usize) -> String {
        format!(
            "{} {}",
            Self::FRAME_CHECK_LABEL,
            Self::check_summary(excluded, suspect)
        )
    }

    pub fn waiting_for(previous: &str) -> String {
        format!("Waiting for {previous}")
    }

    pub const SHOW_IN_FOLDER: &str = "Show in folder";
    pub const OPEN_OUTPUT_FOLDER: &str = "Open output folder";
    pub const MINIMIZE: &str = "Minimize";
    pub const LOCKED_FOOTER: &str =
        "Groups in the batch stay locked in the main window until they finish.";

    pub fn refusing_footer(group: &str) -> String {
        format!("Re-fusing {group}. You can close; it keeps running in the main window.")
    }

    pub const FRAMES_LEFT_OUT: &str = "Frames left out";
    pub const BADGE_EXCLUDED: &str = "Excluded";
    pub const BADGE_SUSPECT: &str = "Suspect";
    pub const SUSPECT_WARNING: &str = "Used in the fusion. Check this area in the result.";
    pub const SWITCH_USED: &str = "Used";
    pub const SWITCH_LEFT_OUT: &str = "Left out";
    pub const REFUSE_GROUP: &str = "Re-fuse group";
    pub const REFUSING_BUTTON: &str = "Re-fusing…";

    /// The deciding metrics of a frame in mono: "scene match 0.41 · local motion 7.2% of area".
    pub fn metrics_line(deciding: &[MetricValue]) -> String {
        let one = |m: &MetricValue| {
            let v = m.value;
            let value = match m.metric {
                Metric::Inliers => format!("{v:.0}"),
                Metric::InlierRatio
                | Metric::Zncc
                | Metric::GradientOrientation
                | Metric::PerspectiveGain => format!("{v:.2}"),
                Metric::InlierRmse | Metric::TileMedianResidual => format!("{v:.1} px"),
                Metric::InlierCoverage => format!("{v:.0} cells"),
                Metric::Scale => format!("×{v:.3}"),
                Metric::Rotation => format!("{v:.1}°"),
                Metric::Translation => format!("{:.1}% of diagonal", v * 100.0),
                Metric::TileOutlierFraction | Metric::TileCoherentCluster => {
                    format!("{:.1}% of area", v * 100.0)
                }
                Metric::AlignmentFailed => return m.metric.short_label().to_owned(),
            };
            format!("{} {value}", m.metric.short_label())
        };
        deciding.iter().map(one).collect::<Vec<_>>().join(" · ")
    }

    #[cfg(test)]
    pub fn check_summary(excluded: usize, suspect: usize) -> String {
        format!("{excluded} excluded · {suspect} suspect")
    }

    pub fn frame_number(n: usize) -> String {
        format!("Frame #{n:02}")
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

    pub fn refusing_note(output_file: &str) -> String {
        format!(
            "Re-fusing with the saved alignment. {output_file} is replaced when it finishes; the other groups are untouched."
        )
    }
}
