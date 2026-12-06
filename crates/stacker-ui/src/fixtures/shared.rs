//! Builders the artboard fixtures of every screen share: actions, chips, texts and the wizard's steps and buttons.

use stacker_core::api::*;

/// Small view-data builders every screen's fixtures share.
pub(super) struct ViewParts;

impl ViewParts {
    /// A plain action.
    pub(super) fn action(label: &str, enabled: bool) -> ActionView {
        ActionView {
            label: label.into(),
            enabled,
            tooltip: None,
        }
    }

    /// A chip.
    pub(super) fn chip(label: &str, tone: Tone) -> ChipView {
        ChipView {
            label: label.into(),
            tone,
        }
    }

    /// "1 frame" or "N frames".
    pub(super) fn frames_text(count: usize) -> String {
        if count == 1 {
            "1 frame".into()
        } else {
            format!("{count} frames")
        }
    }

    /// The file name of frame `number`.
    pub(super) fn file_name(number: u32) -> String {
        format!("IMG_{number:04}.CR3")
    }

    /// The three wizard steps with `current` as the one in progress.
    pub(super) fn steps(current: u8) -> Vec<StepView> {
        ["Frames", "Method", "Processing"]
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let number = index as u8 + 1;
                StepView {
                    number,
                    label: (*label).into(),
                    state: if number < current {
                        StepState::Done
                    } else if number == current {
                        StepState::Current
                    } else {
                        StepState::Upcoming
                    },
                }
            })
            .collect()
    }

    /// A wizard footer button.
    pub(super) fn footer_button(
        action: FooterAction,
        label: &str,
        enabled: bool,
        emphasis: Emphasis,
    ) -> FooterButton {
        FooterButton {
            action,
            label: label.into(),
            enabled,
            emphasis,
        }
    }
}
