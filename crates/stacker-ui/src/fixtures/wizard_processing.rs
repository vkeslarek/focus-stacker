//! The wizard's Processing step and the left-out panel.

use super::shared::ViewParts;
use stacker_core::api::*;

/// Which state of the Processing step to build.
#[derive(Clone, Copy)]
pub(super) enum Run {
    /// The batch is running.
    Running,
    /// The batch finished.
    Done,
    /// The batch finished and Group 1 is being fused again, so its left-out toggles are locked.
    Refusing,
}

/// What differs between the states of the Processing step.
struct ProcessingState {
    heading: &'static str,
    summary: &'static str,
    fraction: f32,
    tone: Tone,
    rows: Vec<RunRowView>,
    buttons: Vec<FooterButton>,
    message: MessageView,
    header: HeaderAction,
}

/// Builder of the wizard's Processing step.
pub(super) struct ProcessingFixtures;

impl ProcessingFixtures {
    /// A phase chip of a run row.
    fn phase(label: &str, state: PhaseState) -> PhaseView {
        PhaseView {
            label: label.into(),
            state,
        }
    }

    /// A run row of Group `group`, which starts at frame `group * 5 - 4`.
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

    /// A progress bar as a row's detail.
    fn progress(label: &str, value: &str, fraction: f32) -> RunDetail {
        RunDetail::Progress(ProgressView {
            label: label.into(),
            value_text: value.into(),
            fraction,
        })
    }

    /// A finished row: `kept` of `total` frames fused, with its output path.
    fn stacked_row(group: u32, kept: u32, total: u32) -> RunRowView {
        use PhaseState::Done as D;
        let mut stacked = Self::row(
            group,
            &format!("{kept} of {total} fused"),
            ViewParts::chip("Done", Tone::Success),
            [
                Self::phase("Align", D),
                Self::phase("Check frames", D),
                Self::phase("Fuse", D),
            ],
            RunDetail::Output {
                path_text: format!("stacked/IMG_{:04}_stack.tif", group * 5 - 4),
            },
        );
        stacked.reveal = Some(ViewParts::action("Show in folder", true));
        stacked
    }

    /// The left-out panel of Group 1: one excluded and one suspect frame; `refusing` locks its toggles.
    fn left_out(refusing: bool) -> LeftOutView {
        LeftOutView {
            label: "Frames left out".into(),
            expanded: true,
            summary: CheckSummaryView {
                label: None,
                excluded_text: "1 excluded".into(),
                suspect_text: "1 suspect".into(),
            },
            rows: Self::left_out_rows(refusing),
            note: if refusing {
                "Re-fusing with the saved alignment. IMG_0006_stack.tif is replaced when it finishes; the other groups are untouched.".into()
            } else {
                "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_0006_stack.tif.".into()
            },
            refuse: ViewParts::action(
                if refusing {
                    "Re-fusing…"
                } else {
                    "Re-fuse group"
                },
                false,
            ),
        }
    }

    /// The excluded frame and the suspect frame of the left-out panel.
    fn left_out_rows(refusing: bool) -> Vec<LeftOutRowView> {
        let frame_row = |item: u32,
                         number: u32,
                         badge: ChipView,
                         reason: &str,
                         warning: Option<&str>,
                         used: bool,
                         enabled: bool| LeftOutRowView {
            item: ItemId(item),
            name: ViewParts::file_name(item),
            index_label: format!("Frame #{number:02}"),
            badge,
            reason: reason.into(),
            warning: warning.map(Into::into),
            metrics_text: "scene match 0.41 · local motion 7.2% of area".into(),
            used,
            changed: false,
            enabled: enabled && !refusing,
            toggle_label: if used { "Used" } else { "Left out" }.into(),
            accessible_label: format!("Frame #{number:02}"),
        };
        vec![
            frame_row(
                8,
                3,
                ViewParts::chip("Excluded", Tone::Danger),
                "The frame does not match the scene.",
                None,
                false,
                true,
            ),
            frame_row(
                9,
                4,
                ViewParts::chip("Suspect", Tone::Warning),
                "Part of the frame moved.",
                Some("Used in the fusion. Check this area in the result."),
                true,
                false,
            ),
        ]
    }

    /// The Processing step in the state `run` names.
    pub(super) fn wizard(run: Run) -> WizardView {
        let state = match run {
            Run::Running => Self::running(),
            Run::Done => Self::finished(false),
            Run::Refusing => Self::finished(true),
        };
        let finished = matches!(run, Run::Done);
        WizardView {
            title: "Focus stacking".into(),
            subtitle: "3 groups · 15 frames · 16-bit TIFF".into(),
            steps: ViewParts::steps(if finished { 4 } else { 3 }),
            step: WizardStep::Processing,
            minimized: false,
            header_action: state.header,
            body: WizardBody::Processing(ProcessingView {
                heading: state.heading.into(),
                summary: state.summary.into(),
                output_directory: "~/Pictures/Macro/stacked".into(),
                fraction: state.fraction,
                tone: state.tone,
                rows: state.rows,
            }),
            footer: FooterView {
                message: Some(state.message),
                buttons: state.buttons,
            },
        }
    }

    /// Group 1 stacked, Group 2 checking frames, Group 3 queued.
    fn running() -> ProcessingState {
        ProcessingState {
            heading: "Stacking 3 groups",
            summary: "1 of 3 done · Group 2 checking frames",
            fraction: 0.46,
            tone: Tone::Accent,
            rows: Self::running_rows(),
            buttons: vec![
                ViewParts::footer_button(
                    FooterAction::Minimize,
                    "Minimize",
                    true,
                    Emphasis::Normal,
                ),
                ViewParts::footer_button(
                    FooterAction::Cancel,
                    "Cancel",
                    true,
                    Emphasis::Destructive,
                ),
            ],
            message: MessageView {
                text: "Groups in the batch stay locked in the main window until they finish."
                    .into(),
                tone: Tone::Muted,
                kind: MessageKind::Busy,
            },
            header: HeaderAction::Minimize(ViewParts::action("Minimize to progress bar", true)),
        }
    }

    /// The rows of a running batch: Group 1 stacked, Group 2 checking frames, Group 3 queued.
    fn running_rows() -> Vec<RunRowView> {
        use PhaseState::{Current, Done as D, Pending};
        let mut second = Self::row(
            2,
            "5 frames in",
            ViewParts::chip("Checking frames", Tone::Accent),
            [
                Self::phase("Align", D),
                Self::phase("Check frames", Current),
                Self::phase("Fuse", Pending),
            ],
            Self::progress("Checking frames for outliers", "14 / 31", 0.45),
        );
        second.check_summary = Some(CheckSummaryView {
            label: Some("Frame check:".into()),
            excluded_text: "2 excluded".into(),
            suspect_text: "1 suspect".into(),
        });
        let mut third = Self::row(
            3,
            "5 frames in",
            ViewParts::chip("Queued", Tone::Muted),
            [
                Self::phase("Align", Pending),
                Self::phase("Check frames", Pending),
                Self::phase("Fuse", Pending),
            ],
            RunDetail::Text {
                text: "Waiting for Group 2".into(),
                tone: Tone::Muted,
            },
        );
        third.dimmed = true;
        vec![Self::stacked_row(1, 5, 5), second, third]
    }

    /// The batch is over: Group 1 left a frame out, Group 3 failed; `refusing` has Group 1 re-fusing.
    fn finished(refusing: bool) -> ProcessingState {
        let rows = Self::finished_rows(refusing);
        if refusing {
            ProcessingState {
                heading: "Stacking 3 groups",
                summary: "2 stacked · 1 failed · re-fusing Group 1",
                fraction: 1.0,
                tone: Tone::Accent,
                rows,
                buttons: vec![ViewParts::footer_button(
                    FooterAction::Close,
                    "Close",
                    true,
                    Emphasis::Primary,
                )],
                message: MessageView {
                    text: "Re-fusing Group 1. You can close; it keeps running in the main window."
                        .into(),
                    tone: Tone::Muted,
                    kind: MessageKind::Busy,
                },
                header: HeaderAction::Close(ViewParts::action("Close", true)),
            }
        } else {
            ProcessingState {
                heading: "Batch finished",
                summary: "2 stacked · 1 failed",
                fraction: 1.0,
                tone: Tone::Success,
                rows,
                buttons: vec![
                    ViewParts::footer_button(
                        FooterAction::OpenOutputFolder,
                        "Open output folder",
                        true,
                        Emphasis::Normal,
                    ),
                    ViewParts::footer_button(FooterAction::Close, "Close", true, Emphasis::Primary),
                ],
                message: MessageView {
                    text: "2 stacked · 1 failed".into(),
                    tone: Tone::Muted,
                    kind: MessageKind::Information,
                },
                header: HeaderAction::Close(ViewParts::action("Close", true)),
            }
        }
    }

    /// The three rows of a finished batch: a stacked group with a left-out panel, another, a failure.
    fn finished_rows(refusing: bool) -> Vec<RunRowView> {
        use PhaseState::{Current, Done as D, Failed, Pending};
        let mut first = Self::stacked_row(1, 4, 5);
        first.left_out = Some(Self::left_out(refusing));
        first.check_summary = Some(CheckSummaryView {
            label: Some("Frame check:".into()),
            excluded_text: "1 excluded".into(),
            suspect_text: "1 suspect".into(),
        });
        if refusing {
            first.chip = ViewParts::chip("Re-fusing", Tone::Accent);
            first.phases = vec![
                Self::phase("Align · reused", D),
                Self::phase("Check frames", D),
                Self::phase("Fuse", Current),
            ];
            first.detail = Self::progress("Re-fusing with the saved alignment", "40%", 0.4);
            first.reveal = None;
        }
        let second = Self::stacked_row(2, 5, 5);
        let failed = Self::row(
            3,
            "5 frames in",
            ViewParts::chip("Failed", Tone::Danger),
            [
                Self::phase("Align", Failed),
                Self::phase("Check frames", Pending),
                Self::phase("Fuse", Pending),
            ],
            RunDetail::Failure {
                reason: "The frames could not be aligned.".into(),
            },
        );
        vec![first, second, failed]
    }
}
