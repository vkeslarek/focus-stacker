//! Builders the artboard fixtures of every screen share: actions, chips, texts and the wizard's steps and buttons.

use stacker_core::api::*;

pub(super) fn act(label: &str, enabled: bool) -> ActionView {
    ActionView {
        label: label.into(),
        enabled,
        tooltip: None,
    }
}

pub(super) fn chip(label: &str, tone: Tone) -> ChipView {
    ChipView {
        label: label.into(),
        tone,
    }
}

pub(super) fn frames_text(n: usize) -> String {
    if n == 1 {
        "1 frame".into()
    } else {
        format!("{n} frames")
    }
}

pub(super) fn file(n: u32) -> String {
    format!("IMG_{n:04}.CR3")
}

pub(super) fn steps(current: u8) -> Vec<StepView> {
    ["Frames", "Method", "Processing"]
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let number = i as u8 + 1;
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

pub(super) fn button(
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
