//! The wizard shell, Frames step and Method step sentences.

use super::*;
use crate::api::view::{FusionChoice, TransformChoice};

/// The sentences of the wizard shell, the Frames step and the Method step.
pub struct WizardText;

impl WizardText {
    pub const WIZARD_TITLE: &str = "Focus stacking";
    pub const STEP_FRAMES: &str = "Frames";
    pub const STEP_METHOD: &str = "Method";
    pub const STEP_PROCESSING: &str = "Processing";
    pub const MINIMIZE_TO_BAR: &str = "Minimize to progress bar";

    pub fn wizard_subtitle(group_count: usize, frame_count: usize) -> String {
        format!(
            "{} · {} · 16-bit TIFF",
            Plural::groups(group_count),
            Plural::frames(frame_count)
        )
    }

    pub const FRAMES_INTRODUCTION: &str = "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.";
    pub const ALL_ON: &str = "All on";
    pub const ALL_OFF: &str = "All off";
    pub const INVERT: &str = "Invert";
    pub const CANNOT_DECODE: &str = "Can't decode";

    /// "24 frames · 22 on".
    pub fn frames_on(total: usize, on: usize) -> String {
        format!("{} · {on} on", Plural::frames(total))
    }

    pub fn frame_index(number: usize) -> String {
        format!("#{n:02}", n = number)
    }

    pub fn frames_will_be_stacked(count: usize) -> String {
        format!("{} will be stacked.", Plural::frames(count))
    }

    pub fn needs_two_frames(group: &str) -> String {
        format!("{group} needs at least 2 frames")
    }

    pub fn method_introduction(group_count: usize) -> String {
        if group_count == 1 {
            "These settings apply to the group in this batch.".to_owned()
        } else {
            format!("These settings apply to all {group_count} groups in this batch.")
        }
    }

    pub const RESET_TO_DEFAULTS: &str = "Reset to defaults";
    pub const ALIGNMENT: &str = "Alignment";
    pub const FUSION: &str = "Fusion";
    pub const DEFAULT: &str = "Default";
    pub const OUTPUT_NOTE: &str = "Output: one 16-bit TIFF per group, saved in the stacked folder.";
    pub const NEXT: &str = "Next";
    pub const BACK: &str = "Back";
    pub const START_STACKING: &str = "Start stacking";
    pub const LEVELS: &str = "Levels";
    pub const ACTIVITY_WINDOW: &str = "Activity window";

    pub const ALIGNMENT_DESCRIPTION: &str = "How frames are lined up before fusing. Refocusing makes each frame slightly larger or smaller, so some correction is almost always needed.";
    pub const FUSION_DESCRIPTION: &str =
        "How the sharp parts of each frame are combined into one image.";

    pub const TRANSFORM_AUTO: (&str, &str) = (
        "Auto",
        "Starts with the simplest model and steps up only when frames don’t line up.",
    );
    pub const TRANSFORM_REPOSITION: (&str, &str) = (
        "Reposition",
        "Shift only. For a rail or stage that moves without any focus breathing.",
    );
    pub const TRANSFORM_SCALE: (&str, &str) = (
        "Scale + translation",
        "Shift and zoom. Corrects focus breathing on a still subject; the usual pick for macro.",
    );
    pub const TRANSFORM_SIMILARITY: (&str, &str) = (
        "Similarity",
        "Adds rotation. For handheld sequences or a stage that twists slightly.",
    );
    pub const TRANSFORM_PERSPECTIVE: (&str, &str) = (
        "Perspective",
        "Full perspective correction for tilted setups. Slowest, and can bend the edges.",
    );
    /// The alignment choices in the order the Method step lists them, each with its label and description.
    pub const TRANSFORM_CHOICES: [(TransformChoice, (&str, &str)); 5] = [
        (TransformChoice::Auto, Self::TRANSFORM_AUTO),
        (TransformChoice::Reposition, Self::TRANSFORM_REPOSITION),
        (TransformChoice::ScaleTranslation, Self::TRANSFORM_SCALE),
        (TransformChoice::Similarity, Self::TRANSFORM_SIMILARITY),
        (TransformChoice::Perspective, Self::TRANSFORM_PERSPECTIVE),
    ];
    pub const FUSION_DEPTH_MAP: (&str, &str) = (
        "Depth map",
        "Takes each pixel from its sharpest frame. Clean, natural colour; best for solid subjects.",
    );
    pub const FUSION_PYRAMID: (&str, &str) = (
        "Pyramid",
        "Blends detail from all frames at several scales. Keeps hairs and bristles, may add halos.",
    );
    /// The fusion choices in the order the Method step lists them, each with its label and description.
    pub const FUSION_CHOICES: [(FusionChoice, (&str, &str)); 2] = [
        (FusionChoice::DepthMap, Self::FUSION_DEPTH_MAP),
        (FusionChoice::Pyramid, Self::FUSION_PYRAMID),
    ];

    pub const SMOOTHING_RADIUS: &str = "Smoothing radius";
    pub const SMOOTHING_RADIUS_HELP: &str = "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges.";
    pub const TRANSITION_WIDTH: &str = "Transition width";
    pub const TRANSITION_WIDTH_HELP: &str = "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp.";
    pub const LEVELS_HELP: &str = "How many scales each frame is split into. More levels cope with large out-of-focus areas; fewer are faster.";
    pub const ACTIVITY_WINDOW_HELP: &str = "The area used to judge which frame is sharpest at each point. Larger is steadier on noisy frames; smaller keeps the finest texture.";

    /// "16 px".
    pub fn pixels(count: u32) -> String {
        format!("{n} px", n = count)
    }

    /// "2.0 frames", "1.0 frame".
    pub fn frames_wide(width: f32) -> String {
        let unit = if width == 1.0 { "frame" } else { "frames" };
        format!("{width:.1} {unit}")
    }

    /// "6 levels", "1 level".
    pub fn levels(count: u32) -> String {
        if count == 1 {
            "1 level".to_owned()
        } else {
            format!("{n} levels", n = count)
        }
    }

    /// "3 × 3".
    pub fn window_option(size: u32) -> String {
        format!("{n} × {n}", n = size)
    }
}
