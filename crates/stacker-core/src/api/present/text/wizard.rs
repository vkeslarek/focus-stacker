//! The wizard shell, Frames step and Method step sentences.

use super::*;
use crate::api::view::{FusionChoice, TransformChoice};

/// The sentences of the wizard shell, the Frames step and the Method step.
pub struct WizardText;

impl WizardText {
    /// The heading of the wizard.
    pub const WIZARD_TITLE: &str = "Focus stacking";
    /// The name of the Frames step.
    pub const STEP_FRAMES: &str = "Frames";
    /// The name of the Method step.
    pub const STEP_METHOD: &str = "Method";
    /// The name of the Processing step.
    pub const STEP_PROCESSING: &str = "Processing";
    /// The label of the header button that minimizes the wizard to the progress bar.
    pub const MINIMIZE_TO_BAR: &str = "Minimize to progress bar";

    /// The line under the heading: the group and frame counts and the output format.
    pub fn wizard_subtitle(group_count: usize, frame_count: usize) -> String {
        format!(
            "{} · {} · 16-bit TIFF",
            Plural::groups(group_count),
            Plural::frames(frame_count)
        )
    }

    /// The sentence above the groups on the Frames step.
    pub const FRAMES_INTRODUCTION: &str = "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.";
    /// The label of the quick action that switches every frame on.
    pub const ALL_ON: &str = "All on";
    /// The label of the quick action that switches every frame off.
    pub const ALL_OFF: &str = "All off";
    /// The label of the quick action that flips every frame.
    pub const INVERT: &str = "Invert";
    /// The badge of a file that cannot be decoded.
    pub const CANNOT_DECODE: &str = "Can't decode";

    /// "24 frames · 22 on".
    pub fn frames_on(total: usize, on: usize) -> String {
        format!("{} · {on} on", Plural::frames(total))
    }

    /// The position of a frame in its group, such as `#07`.
    pub fn frame_index(number: usize) -> String {
        format!("#{n:02}", n = number)
    }

    /// The footer message that says how many frames will be stacked.
    pub fn frames_will_be_stacked(count: usize) -> String {
        format!("{} will be stacked.", Plural::frames(count))
    }

    /// The message that blocks Next for a group with fewer than two frames.
    pub fn needs_two_frames(group: &str) -> String {
        format!("{group} needs at least 2 frames")
    }

    /// The sentence above the Method controls, for one group or for all.
    pub fn method_introduction(group_count: usize) -> String {
        if group_count == 1 {
            "These settings apply to the group in this batch.".to_owned()
        } else {
            format!("These settings apply to all {group_count} groups in this batch.")
        }
    }

    /// The label of the button that resets the parameters.
    pub const RESET_TO_DEFAULTS: &str = "Reset to defaults";
    /// The title of the alignment choices.
    pub const ALIGNMENT: &str = "Alignment";
    /// The title of the fusion choices.
    pub const FUSION: &str = "Fusion";
    /// The marker of the default option.
    pub const DEFAULT: &str = "Default";
    /// The footer note of the Method step about the output files.
    pub const OUTPUT_NOTE: &str = "Output: one 16-bit TIFF per group, saved in the stacked folder.";
    /// The label of the Next button.
    pub const NEXT: &str = "Next";
    /// The label of the Back button.
    pub const BACK: &str = "Back";
    /// The label of the button that starts the batch.
    pub const START_STACKING: &str = "Start stacking";
    /// The label of the pyramid levels control.
    pub const LEVELS: &str = "Levels";
    /// The label of the activity window control.
    pub const ACTIVITY_WINDOW: &str = "Activity window";

    /// The text under the alignment title.
    pub const ALIGNMENT_DESCRIPTION: &str = "How frames are lined up before fusing. Refocusing makes each frame slightly larger or smaller, so some correction is almost always needed.";
    /// The text under the fusion title.
    pub const FUSION_DESCRIPTION: &str =
        "How the sharp parts of each frame are combined into one image.";

    /// The label and description of the Auto alignment.
    pub const TRANSFORM_AUTO: (&str, &str) = (
        "Auto",
        "Starts with the simplest model and steps up only when frames don’t line up.",
    );
    /// The label and description of the Reposition alignment.
    pub const TRANSFORM_REPOSITION: (&str, &str) = (
        "Reposition",
        "Shift only. For a rail or stage that moves without any focus breathing.",
    );
    /// The label and description of the scale and translation alignment.
    pub const TRANSFORM_SCALE: (&str, &str) = (
        "Scale + translation",
        "Shift and zoom. Corrects focus breathing on a still subject; the usual pick for macro.",
    );
    /// The label and description of the Similarity alignment.
    pub const TRANSFORM_SIMILARITY: (&str, &str) = (
        "Similarity",
        "Adds rotation. For handheld sequences or a stage that twists slightly.",
    );
    /// The label and description of the Perspective alignment.
    pub const TRANSFORM_PERSPECTIVE: (&str, &str) = (
        "Perspective",
        "Full perspective correction for tilted setups. Slowest, and can bend the edges.",
    );
    /// The alignment choices in the order the Method step lists them, each with its label and
    /// description.
    pub const TRANSFORM_CHOICES: [(TransformChoice, (&str, &str)); 5] = [
        (TransformChoice::Auto, Self::TRANSFORM_AUTO),
        (TransformChoice::Reposition, Self::TRANSFORM_REPOSITION),
        (TransformChoice::ScaleTranslation, Self::TRANSFORM_SCALE),
        (TransformChoice::Similarity, Self::TRANSFORM_SIMILARITY),
        (TransformChoice::Perspective, Self::TRANSFORM_PERSPECTIVE),
    ];
    /// The label and description of the depth map fusion.
    pub const FUSION_DEPTH_MAP: (&str, &str) = (
        "Depth map",
        "Takes each pixel from its sharpest frame. Clean, natural colour; best for solid subjects.",
    );
    /// The label and description of the pyramid fusion.
    pub const FUSION_PYRAMID: (&str, &str) = (
        "Pyramid",
        "Blends detail from all frames at several scales. Keeps hairs and bristles, may add halos.",
    );
    /// The fusion choices in the order the Method step lists them, each with its label and
    /// description.
    pub const FUSION_CHOICES: [(FusionChoice, (&str, &str)); 2] = [
        (FusionChoice::DepthMap, Self::FUSION_DEPTH_MAP),
        (FusionChoice::Pyramid, Self::FUSION_PYRAMID),
    ];

    /// The label of the smoothing radius control.
    pub const SMOOTHING_RADIUS: &str = "Smoothing radius";
    /// The help text of the smoothing radius.
    pub const SMOOTHING_RADIUS_HELP: &str = "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges.";
    /// The label of the transition width control.
    pub const TRANSITION_WIDTH: &str = "Transition width";
    /// The help text of the transition width.
    pub const TRANSITION_WIDTH_HELP: &str = "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp.";
    /// The help text of the pyramid levels.
    pub const LEVELS_HELP: &str = "How many scales each frame is split into. More levels cope with large out-of-focus areas; fewer are faster.";
    /// The help text of the activity window.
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
