//! The wizard's Processing step and the left-out panel.

use super::shared::{act, button, chip, file, steps};
use stacker_core::api::*;

#[derive(Clone, Copy)]
pub(super) enum Run {
    Running,
    Done,
    Refusing,
}

fn phase(label: &str, state: PhaseState) -> PhaseView {
    PhaseView {
        label: label.into(),
        state,
    }
}

fn row(
    group: u32,
    frames: &str,
    chip_view: ChipView,
    phases: [PhaseView; 3],
    detail: RunDetail,
) -> RunRowView {
    RunRowView {
        group: GroupId(group),
        title: format!("Group {group}"),
        frames_text: frames.into(),
        thumbnail: Some(ItemId(group * 5 - 4)),
        dimmed: false,
        chip: chip_view,
        phases: phases.into(),
        detail,
        check_summary: None,
        reveal: None,
        left_out: None,
    }
}

fn progress(label: &str, value: &str, fraction: f32) -> RunDetail {
    RunDetail::Progress(ProgressView {
        label: label.into(),
        value_text: value.into(),
        fraction,
    })
}

fn stacked_row(group: u32, kept: u32, total: u32) -> RunRowView {
    use PhaseState::Done as D;
    let mut r = row(
        group,
        &format!("{kept} of {total} fused"),
        chip("Done", Tone::Success),
        [
            phase("Align", D),
            phase("Check frames", D),
            phase("Fuse", D),
        ],
        RunDetail::Output {
            path_text: format!("stacked/IMG_{:04}_stack.tif", group * 5 - 4),
        },
    );
    r.reveal = Some(act("Show in folder", true));
    r
}

fn left_out(refusing: bool) -> LeftOutView {
    let row = |item: u32,
               n: u32,
               badge: ChipView,
               reason: &str,
               warning: Option<&str>,
               used: bool,
               enabled: bool| LeftOutRowView {
        item: ItemId(item),
        name: file(item),
        index_label: format!("Frame #{n:02}"),
        badge,
        reason: reason.into(),
        warning: warning.map(Into::into),
        metrics_text: "scene match 0.41 · local motion 7.2% of area".into(),
        used,
        changed: false,
        enabled: enabled && !refusing,
        toggle_label: if used { "Used" } else { "Left out" }.into(),
        accessible_label: format!("Frame #{n:02}"),
    };
    LeftOutView {
        label: "Frames left out".into(),
        expanded: true,
        summary: CheckSummaryView {
            label: None,
            excluded_text: "1 excluded".into(),
            suspect_text: "1 suspect".into(),
        },
        rows: vec![
            row(
                8,
                3,
                chip("Excluded", Tone::Danger),
                "The frame does not match the scene.",
                None,
                false,
                true,
            ),
            row(
                9,
                4,
                chip("Suspect", Tone::Warning),
                "Part of the frame moved.",
                Some("Used in the fusion. Check this area in the result."),
                true,
                false,
            ),
        ],
        note: if refusing {
            "Re-fusing with the saved alignment. IMG_0006_stack.tif is replaced when it finishes; the other groups are untouched.".into()
        } else {
            "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_0006_stack.tif.".into()
        },
        refuse: act(
            if refusing {
                "Re-fusing…"
            } else {
                "Re-fuse group"
            },
            false,
        ),
    }
}

pub(super) fn wizard_processing(run: Run) -> WizardView {
    use PhaseState::{Current, Done as D, Failed, Pending};
    let (heading, summary, fraction, tone, rows, buttons, message, header) = match run {
        Run::Running => {
            let mut second = row(
                2,
                "5 frames in",
                chip("Checking frames", Tone::Accent),
                [
                    phase("Align", D),
                    phase("Check frames", Current),
                    phase("Fuse", Pending),
                ],
                progress("Checking frames for outliers", "14 / 31", 0.45),
            );
            second.check_summary = Some(CheckSummaryView {
                label: Some("Frame check:".into()),
                excluded_text: "2 excluded".into(),
                suspect_text: "1 suspect".into(),
            });
            let mut third = row(
                3,
                "5 frames in",
                chip("Queued", Tone::Muted),
                [
                    phase("Align", Pending),
                    phase("Check frames", Pending),
                    phase("Fuse", Pending),
                ],
                RunDetail::Text {
                    text: "Waiting for Group 2".into(),
                    tone: Tone::Muted,
                },
            );
            third.dimmed = true;
            (
                "Stacking 3 groups",
                "1 of 3 done · Group 2 checking frames",
                0.46,
                Tone::Accent,
                vec![stacked_row(1, 5, 5), second, third],
                vec![
                    button(FooterAction::Minimize, "Minimize", true, Emphasis::Normal),
                    button(FooterAction::Cancel, "Cancel", true, Emphasis::Destructive),
                ],
                MessageView {
                    text: "Groups in the batch stay locked in the main window until they finish."
                        .into(),
                    tone: Tone::Muted,
                    kind: MessageKind::Busy,
                },
                HeaderAction::Minimize(act("Minimize to progress bar", true)),
            )
        }
        Run::Done | Run::Refusing => {
            let refusing = matches!(run, Run::Refusing);
            let mut first = stacked_row(1, 4, 5);
            first.left_out = Some(left_out(refusing));
            first.check_summary = Some(CheckSummaryView {
                label: Some("Frame check:".into()),
                excluded_text: "1 excluded".into(),
                suspect_text: "1 suspect".into(),
            });
            if refusing {
                first.chip = chip("Re-fusing", Tone::Accent);
                first.phases = vec![
                    phase("Align · reused", D),
                    phase("Check frames", D),
                    phase("Fuse", Current),
                ];
                first.detail = progress("Re-fusing with the saved alignment", "40%", 0.4);
                first.reveal = None;
            }
            let second = stacked_row(2, 5, 5);
            let failed = row(
                3,
                "5 frames in",
                chip("Failed", Tone::Danger),
                [
                    phase("Align", Failed),
                    phase("Check frames", Pending),
                    phase("Fuse", Pending),
                ],
                RunDetail::Failure {
                    reason: "The frames could not be aligned.".into(),
                },
            );
            if refusing {
                (
                    "Stacking 3 groups",
                    "2 stacked · 1 failed · re-fusing Group 1",
                    1.0,
                    Tone::Accent,
                    vec![first, second, failed],
                    vec![button(
                        FooterAction::Close,
                        "Close",
                        true,
                        Emphasis::Primary,
                    )],
                    MessageView {
                        text:
                            "Re-fusing Group 1. You can close; it keeps running in the main window."
                                .into(),
                        tone: Tone::Muted,
                        kind: MessageKind::Busy,
                    },
                    HeaderAction::Close(act("Close", true)),
                )
            } else {
                (
                    "Batch finished",
                    "2 stacked · 1 failed",
                    1.0,
                    Tone::Success,
                    vec![first, second, failed],
                    vec![
                        button(
                            FooterAction::OpenOutputFolder,
                            "Open output folder",
                            true,
                            Emphasis::Normal,
                        ),
                        button(FooterAction::Close, "Close", true, Emphasis::Primary),
                    ],
                    MessageView {
                        text: "2 stacked · 1 failed".into(),
                        tone: Tone::Muted,
                        kind: MessageKind::Info,
                    },
                    HeaderAction::Close(act("Close", true)),
                )
            }
        }
    };
    let finished = matches!(run, Run::Done);
    WizardView {
        title: "Focus stacking".into(),
        subtitle: "3 groups · 15 frames · 16-bit TIFF".into(),
        steps: steps(if finished { 4 } else { 3 }),
        step: WizardStep::Processing,
        minimized: false,
        header_action: header,
        body: WizardBody::Processing(ProcessingView {
            heading: heading.into(),
            summary: summary.into(),
            output_dir: "~/Pictures/Macro/stacked".into(),
            fraction,
            tone,
            rows,
        }),
        footer: FooterView {
            message: Some(message),
            buttons,
        },
    }
}
