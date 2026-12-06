//! The wizard's Method step.

use super::shared::{act, button, steps};
use stacker_core::api::*;

fn choice<K>(
    key: K,
    label: &str,
    description: &str,
    default: bool,
    selected: bool,
) -> ChoiceView<K> {
    ChoiceView {
        key,
        label: label.into(),
        description: description.into(),
        default_label: default.then(|| "Default".into()),
        selected,
    }
}

fn slider(
    key: ParamKey,
    label: &str,
    value: f64,
    range: (f64, f64, f64),
    texts: [&str; 3],
    help: &str,
) -> ParamView {
    ParamView::Slider {
        key,
        label: label.into(),
        value,
        min: range.0,
        max: range.1,
        step: range.2,
        value_text: texts[0].into(),
        min_text: texts[1].into(),
        max_text: texts[2].into(),
        help: help.into(),
        modified: false,
    }
}

pub(super) fn wizard_method(pyramid: bool) -> WizardView {
    let alignment = ChoiceGroupView {
        title: "Alignment".into(),
        description: "How frames are lined up before fusing. Refocusing makes each frame slightly larger or smaller, so some correction is almost always needed.".into(),
        options: vec![
            choice(TransformChoice::Auto, "Auto", "Starts with the simplest model and steps up only when frames don’t line up.", true, true),
            choice(TransformChoice::Reposition, "Reposition", "Shift only. For a rail or stage that moves without any focus breathing.", false, false),
            choice(TransformChoice::ScaleTranslation, "Scale + translation", "Shift and zoom. Corrects focus breathing on a still subject; the usual pick for macro.", false, false),
            choice(TransformChoice::Similarity, "Similarity", "Adds rotation. For handheld sequences or a stage that twists slightly.", false, false),
            choice(TransformChoice::Perspective, "Perspective", "Full perspective correction for tilted setups. Slowest, and can bend the edges.", false, false),
        ],
    };
    let fusion = ChoiceGroupView {
        title: "Fusion".into(),
        description: "How the sharp parts of each frame are combined into one image.".into(),
        options: vec![
            choice(
                FusionChoice::DepthMap,
                "Depth map",
                "Takes each pixel from its sharpest frame. Clean, natural colour; best for solid subjects.",
                true,
                !pyramid,
            ),
            choice(
                FusionChoice::Pyramid,
                "Pyramid",
                "Blends detail from all frames at several scales. Keeps hairs and bristles, may add halos.",
                false,
                pyramid,
            ),
        ],
    };
    let params = if pyramid {
        vec![
            slider(ParamKey::PyramidLevels, "Levels", 6.0, (1.0, 8.0, 1.0), ["6 levels", "1 level", "8 levels"], "How many scales each frame is split into. More levels cope with large out-of-focus areas; fewer are faster."),
            ParamView::Segmented {
                key: ParamKey::ActivityWindow,
                label: "Activity window".into(),
                options: [3.0, 5.0, 7.0]
                    .iter()
                    .map(|&n| SegmentView {
                        label: format!("{n} × {n}"),
                        value: n,
                        selected: n == 5.0,
                    })
                    .collect(),
                help: "The area used to judge which frame is sharpest at each point. Larger is steadier on noisy frames; smaller keeps the finest texture.".into(),
                modified: false,
            },
        ]
    } else {
        vec![
            slider(
                ParamKey::SmoothingRadius,
                "Smoothing radius",
                16.0,
                (0.0, 64.0, 4.0),
                ["16 px", "0 px", "64 px"],
                "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges.",
            ),
            slider(
                ParamKey::TransitionWidth,
                "Transition width",
                2.0,
                (1.0, 5.0, 0.5),
                ["2.0 frames", "1.0 frame", "5.0 frames"],
                "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp.",
            ),
        ]
    };
    WizardView {
        title: "Focus stacking".into(),
        subtitle: "3 groups · 15 frames · 16-bit TIFF".into(),
        steps: steps(2),
        step: WizardStep::Method,
        minimized: false,
        header_action: HeaderAction::Close(act("Close", true)),
        body: WizardBody::Method(MethodView {
            intro: "These settings apply to all 3 groups in this batch.".into(),
            reset: act("Reset to defaults", false),
            alignment,
            fusion,
            params,
        }),
        footer: FooterView {
            message: Some(MessageView {
                text: "Output: one 16-bit TIFF per group, saved in the stacked folder.".into(),
                tone: Tone::Muted,
                kind: MessageKind::Info,
            }),
            buttons: vec![
                button(FooterAction::Back, "Back", true, Emphasis::Normal),
                button(
                    FooterAction::Start,
                    "Start stacking",
                    true,
                    Emphasis::Primary,
                ),
            ],
        },
    }
}
