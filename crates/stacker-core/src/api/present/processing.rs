//! The Processing step: batch summary, one row per group, the frames each
//! done group left out and the re-fuse (Wizard AC 11-17).

use super::batch::BatchPresenter;
use super::text::{BatchText, BrowserText, DialogText, ProcessingText, StatusText};
use crate::api::ItemId;
use crate::api::shell::Shell;
use crate::api::view::*;
use crate::library::{GroupId, Library};
use crate::outlier::FrameAnalysis;
use crate::outlier::classify::FrameClass;
use crate::session::Session;
use crate::stack::batch::{
    ALIGN_START, BatchState, CHECK_START, FUSE_START, GroupRun, GroupRunState,
};
use crate::stack::settings::MethodChoice;
use crate::wizard::{Wizard, WizardFrame};
use std::path::Path;

/// What the wizard shows on its Processing step besides the stepper.
pub(super) struct Parts {
    /// The Processing step content.
    pub body: ProcessingView,
    /// The footer of the Processing step.
    pub footer: FooterView,
    /// The batch is over (or only a re-fuse still runs): the step is checked
    /// and the header offers Close.
    pub over: bool,
}

/// How many groups of a batch ended in each way, and how many there are.
struct RunCounts {
    /// Groups that are done.
    stacked: usize,
    /// Groups that failed.
    failed: usize,
    /// Groups that were cancelled.
    cancelled: usize,
    /// Groups in the batch.
    total: usize,
}

impl RunCounts {
    /// Counts the groups of `batch` by their run state.
    fn of(batch: &BatchState) -> RunCounts {
        let count = |condition: &dyn Fn(&GroupRunState) -> bool| {
            batch
                .groups
                .iter()
                .filter(|run| condition(&run.state))
                .count()
        };
        RunCounts {
            stacked: count(&|state| matches!(state, GroupRunState::Done { .. })),
            failed: count(&|state| matches!(state, GroupRunState::Failed { .. })),
            cancelled: count(&|state| matches!(state, GroupRunState::Cancelled)),
            total: batch.groups.len(),
        }
    }
}

/// Builds the Processing step of the wizard: the batch summary, one row per group, the frames each
/// done group left out and the re-fuse.
pub struct ProcessingPresenter;

impl ProcessingPresenter {
    /// The Processing step's body and footer; `None` while no batch exists.
    pub(super) fn parts(session: &Session, shell: &Shell, home: Option<&Path>) -> Option<Parts> {
        let wizard = session.wizard()?;
        let batch = wizard.batch()?;
        let refusing_run = batch
            .groups
            .iter()
            .find(|run| Self::is_refusing(shell, run));
        let over = batch
            .groups
            .iter()
            .all(|run| run.state.is_final() || Self::is_refusing(shell, run));
        let counts = RunCounts::of(batch);
        let (heading, summary, fraction, tone) =
            Self::heading_and_summary(wizard, batch, &counts, over, refusing_run);
        let rows = Self::rows(session, shell, wizard, batch);
        let output_directory = session
            .current_directory()
            .map(|session_directory| {
                BrowserText::display_path(&session_directory.join("stacked"), home)
            })
            .unwrap_or_default();
        let body = ProcessingView {
            heading,
            summary,
            output_directory,
            fraction,
            tone,
            rows,
        };
        let footer = Self::footer(wizard, refusing_run, over);
        Some(Parts { body, footer, over })
    }

    /// Whether `run` is a group that is being fused again (the batch itself is over).
    fn is_refusing(shell: &Shell, run: &GroupRun) -> bool {
        shell.refusing.contains(&run.group) && matches!(run.state, GroupRunState::Fusing)
    }

    /// The name of a group of the wizard; empty when the group is unknown.
    fn group_name(wizard: &Wizard, id: GroupId) -> String {
        wizard
            .groups()
            .iter()
            .find(|group| group.id == id)
            .map_or_else(String::new, |group| group.name.clone())
    }

    /// The heading, summary, progress fraction and tone of the batch.
    fn heading_and_summary(
        wizard: &Wizard,
        batch: &BatchState,
        counts: &RunCounts,
        over: bool,
        refusing_run: Option<&GroupRun>,
    ) -> (String, String, f32, Tone) {
        let RunCounts {
            stacked,
            failed,
            cancelled,
            total,
        } = *counts;
        if !over {
            let current = batch
                .groups
                .iter()
                .find(|run| !matches!(run.state, GroupRunState::Queued) && !run.state.is_final())
                .or_else(|| batch.groups.iter().find(|run| !run.state.is_final()));
            let summary = current.map_or_else(String::new, |run| {
                ProcessingText::running_summary(
                    stacked,
                    total,
                    &Self::group_name(wizard, run.group),
                    &BatchPresenter::phase_label(&run.state).to_lowercase(),
                )
            });
            (
                ProcessingText::stacking_heading(total),
                summary,
                BatchPresenter::batch_fraction(batch),
                Tone::Accent,
            )
        } else if cancelled > 0 {
            (
                ProcessingText::BATCH_CANCELLED.to_owned(),
                ProcessingText::cancelled_summary(stacked, cancelled),
                stacked as f32 / total.max(1) as f32,
                Tone::Muted,
            )
        } else {
            let summary = match refusing_run {
                Some(run) => ProcessingText::refusing_summary(
                    stacked,
                    failed,
                    &Self::group_name(wizard, run.group),
                ),
                None => ProcessingText::finished_summary(stacked, failed),
            };
            (
                ProcessingText::BATCH_FINISHED.to_owned(),
                summary,
                1.0,
                Tone::Success,
            )
        }
    }

    /// One row per group of the batch.
    fn rows(
        session: &Session,
        shell: &Shell,
        wizard: &Wizard,
        batch: &BatchState,
    ) -> Vec<RunRowView> {
        // The first done group that left frames out opens by itself (design.md).
        let first_done = batch
            .groups
            .iter()
            .find(|run| {
                (matches!(run.state, GroupRunState::Done { .. }) || Self::is_refusing(shell, run))
                    && !wizard.flagged_frames(run.group).is_empty()
            })
            .map(|run| run.group);
        batch
            .groups
            .iter()
            .enumerate()
            .map(|(position, run)| {
                let previous = position
                    .checked_sub(1)
                    .map(|before| Self::group_name(wizard, batch.groups[before].group));
                let open_by_default = first_done == Some(run.group);
                Self::row(
                    session,
                    shell,
                    wizard,
                    run,
                    previous,
                    Self::is_refusing(shell, run),
                    open_by_default,
                )
            })
            .collect()
    }

    /// The footer: the re-fuse notice, the closing buttons, or the lock notice with Minimize and
    /// Cancel while the batch runs.
    fn footer(wizard: &Wizard, refusing_run: Option<&GroupRun>, over: bool) -> FooterView {
        if let Some(run) = refusing_run {
            FooterView {
                message: Some(MessageView {
                    text: ProcessingText::refusing_footer(&Self::group_name(wizard, run.group)),
                    tone: Tone::Neutral,
                    kind: MessageKind::Busy,
                }),
                buttons: Self::finished_buttons(),
            }
        } else if over {
            FooterView {
                message: None,
                buttons: Self::finished_buttons(),
            }
        } else {
            FooterView {
                message: Some(MessageView {
                    text: ProcessingText::LOCKED_FOOTER.into(),
                    tone: Tone::Neutral,
                    kind: MessageKind::Information,
                }),
                buttons: vec![
                    FooterButton {
                        action: FooterAction::Minimize,
                        label: ProcessingText::MINIMIZE.into(),
                        enabled: true,
                        emphasis: Emphasis::Normal,
                    },
                    FooterButton {
                        action: FooterAction::Cancel,
                        label: BatchText::CANCEL.into(),
                        enabled: true,
                        emphasis: Emphasis::Destructive,
                    },
                ],
            }
        }
    }

    /// The footer buttons of a finished batch: open the output folder and close.
    fn finished_buttons() -> Vec<FooterButton> {
        vec![
            FooterButton {
                action: FooterAction::OpenOutputFolder,
                label: ProcessingText::OPEN_OUTPUT_FOLDER.into(),
                enabled: true,
                emphasis: Emphasis::Normal,
            },
            FooterButton {
                action: FooterAction::Close,
                label: DialogText::CLOSE.into(),
                enabled: true,
                emphasis: Emphasis::Primary,
            },
        ]
    }

    /// A chip with `label` and `tone`.
    fn chip(label: &str, tone: Tone) -> ChipView {
        ChipView {
            label: label.to_owned(),
            tone,
        }
    }

    /// The file name of `path`, or an empty text when it has none.
    fn file_name(path: &Path) -> String {
        path.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    /// The phase a failed group stopped in, from how far it had come.
    fn failed_phase(progress: f32) -> usize {
        if progress < CHECK_START {
            0
        } else if progress < FUSE_START {
            1
        } else {
            2
        }
    }

    /// The three phases of a group with their states; while `refusing`, alignment counts as done.
    fn phases(state: &GroupRunState, progress: f32, refusing: bool) -> Vec<PhaseView> {
        use PhaseState::{Current, Done, Failed, Pending};
        let states = if refusing {
            [Done, Done, Current]
        } else {
            match state {
                GroupRunState::Queued => [Pending, Pending, Pending],
                GroupRunState::Aligning => [Current, Pending, Pending],
                GroupRunState::Checking => [Done, Current, Pending],
                GroupRunState::Fusing => [Done, Done, Current],
                GroupRunState::Done { .. } => [Done, Done, Done],
                GroupRunState::Cancelled => [Done, Pending, Pending],
                GroupRunState::Failed { .. } => {
                    let at = Self::failed_phase(progress);
                    std::array::from_fn(|position| match position.cmp(&at) {
                        std::cmp::Ordering::Less => Done,
                        std::cmp::Ordering::Equal => Failed,
                        std::cmp::Ordering::Greater => Pending,
                    })
                }
            }
        };
        let labels = [
            if refusing {
                ProcessingText::PHASE_ALIGN_REUSED
            } else {
                ProcessingText::PHASE_ALIGN
            },
            ProcessingText::PHASE_CHECK,
            ProcessingText::PHASE_FUSE,
        ];
        labels
            .into_iter()
            .zip(states)
            .map(|(label, state)| PhaseView {
                label: label.into(),
                state,
            })
            .collect()
    }

    /// The part of `progress` that lies between `from` and `to`, 0.0 to 1.0.
    fn within(progress: f32, from: f32, to: f32) -> f32 {
        ((progress - from) / (to - from)).clamp(0.0, 1.0)
    }

    /// The "show in folder" action of a finished row.
    fn reveal_action() -> ActionView {
        ActionView {
            label: ProcessingText::SHOW_IN_FOLDER.into(),
            enabled: true,
            tooltip: None,
        }
    }

    /// The row of the group of `run`; `previous` is the name of the group it waits for, if any.
    fn row(
        session: &Session,
        shell: &Shell,
        wizard: &Wizard,
        run: &GroupRun,
        previous: Option<String>,
        refusing: bool,
        open_by_default: bool,
    ) -> RunRowView {
        let group = wizard
            .groups()
            .iter()
            .find(|found_group| found_group.id == run.group);
        let title = group.map_or_else(String::new, |found_group| found_group.name.clone());
        let planned = wizard.planned_items(run.group);
        let total = planned.len();
        let done = matches!(run.state, GroupRunState::Done { .. });
        let frames_text = Self::frames_text(wizard, run, total, done || refusing);
        let chip = Self::state_chip(&run.state, refusing);
        let detail = Self::run_detail(wizard, run, previous, refusing, total);

        let summary = Self::check_summary(run);
        let has_left_out = (done || refusing) && !wizard.flagged_frames(run.group).is_empty();
        let fusing_or_done = done || refusing || matches!(run.state, GroupRunState::Fusing);
        let check_summary = (fusing_or_done && !has_left_out).then(|| CheckSummaryView {
            label: Some(ProcessingText::FRAME_CHECK_LABEL.into()),
            ..summary.clone()
        });
        let left_out = has_left_out.then(|| {
            let toggled = shell.left_out_expanded.contains(&run.group);
            Self::left_out(
                session,
                shell,
                wizard,
                run,
                summary,
                refusing,
                open_by_default != toggled,
            )
        });
        let thumbnail = planned.get(total / 2).copied();
        RunRowView {
            group: run.group,
            title,
            frames_text,
            thumbnail,
            dimmed: matches!(
                run.state,
                GroupRunState::Queued | GroupRunState::Failed { .. } | GroupRunState::Cancelled
            ),
            chip,
            phases: Self::phases(&run.state, run.progress, refusing),
            detail,
            check_summary,
            reveal: (done && !refusing).then(Self::reveal_action),
            left_out,
        }
    }

    /// The panel of the frames of the run's group that processing left out or flagged, with the
    /// button that fuses again.
    fn left_out(
        session: &Session,
        shell: &Shell,
        wizard: &Wizard,
        run: &GroupRun,
        summary: CheckSummaryView,
        refusing: bool,
        expanded: bool,
    ) -> LeftOutView {
        let library = session.library();
        let planned = wizard.planned_items(run.group);
        // A re-fuse replaces the file the group made before.
        let output_file = match (&run.state, shell.outputs.get(&run.group)) {
            (GroupRunState::Done { output }, _) => Self::file_name(output),
            (_, Some(kept)) => Self::file_name(&kept.path),
            _ => String::new(),
        };
        let mut changed_any = false;
        let rows = wizard
            .flagged_frames(run.group)
            .into_iter()
            .map(|frame| {
                let (row, changed) = Self::left_out_row(frame, library, &planned, refusing);
                changed_any |= changed;
                row
            })
            .collect();
        LeftOutView {
            label: ProcessingText::FRAMES_LEFT_OUT.into(),
            expanded,
            summary,
            rows,
            note: if refusing {
                ProcessingText::refusing_note(&output_file)
            } else {
                ProcessingText::refuse_note(&output_file, changed_any)
            },
            refuse: ActionView {
                label: if refusing {
                    ProcessingText::REFUSING_BUTTON.into()
                } else {
                    ProcessingText::REFUSE_GROUP.into()
                },
                enabled: changed_any && !refusing,
                tooltip: None,
            },
        }
    }

    /// The chip a row shows for its group's run state; a re-fuse overrides it.
    fn state_chip(state: &GroupRunState, refusing: bool) -> ChipView {
        if refusing {
            Self::chip(ProcessingText::CHIP_REFUSING, Tone::Accent)
        } else {
            match state {
                GroupRunState::Queued => Self::chip(BatchText::CHIP_QUEUED, Tone::Muted),
                GroupRunState::Aligning => {
                    Self::chip(ProcessingText::CHIP_ALIGNING_ROW, Tone::Accent)
                }
                GroupRunState::Checking => Self::chip(BatchText::CHIP_CHECKING, Tone::Accent),
                GroupRunState::Fusing => Self::chip(BatchText::CHIP_FUSING, Tone::Accent),
                GroupRunState::Done { .. } => Self::chip(ProcessingText::CHIP_DONE, Tone::Success),
                GroupRunState::Failed { .. } => {
                    Self::chip(ProcessingText::CHIP_FAILED, Tone::Danger)
                }
                GroupRunState::Cancelled => Self::chip(ProcessingText::CHIP_CANCELLED, Tone::Muted),
            }
        }
    }

    /// The detail line of a row: progress, queue position, output path, failure or cancellation.
    fn run_detail(
        wizard: &Wizard,
        run: &GroupRun,
        previous: Option<String>,
        refusing: bool,
        total: usize,
    ) -> RunDetail {
        if refusing {
            RunDetail::Progress(ProgressView {
                label: ProcessingText::REFUSING_DETAIL.into(),
                value_text: StatusText::percent(run.progress),
                fraction: run.progress,
            })
        } else {
            match &run.state {
                GroupRunState::Queued => RunDetail::Text {
                    text: previous.map_or_else(
                        || ProcessingText::WAITING_TO_START.to_owned(),
                        |previous_name| ProcessingText::waiting_for(&previous_name),
                    ),
                    tone: Tone::Muted,
                },
                GroupRunState::Aligning => {
                    let fraction = Self::within(run.progress, ALIGN_START, CHECK_START);
                    RunDetail::Progress(ProgressView {
                        label: ProcessingText::ALIGNING_FRAMES.into(),
                        value_text: BrowserText::counter(
                            (fraction * total as f32).round() as usize,
                            total,
                        ),
                        fraction,
                    })
                }
                GroupRunState::Checking => {
                    let (checked, checked_total) = run
                        .checked
                        .map_or((0, 0), |progress| (progress.done, progress.total));
                    RunDetail::Progress(ProgressView {
                        label: ProcessingText::CHECKING_FOR_OUTLIERS.into(),
                        value_text: BrowserText::counter(checked, checked_total),
                        fraction: Self::within(run.progress, CHECK_START, FUSE_START),
                    })
                }
                GroupRunState::Fusing => Self::fusing_detail(wizard, run),
                GroupRunState::Done { output } => RunDetail::Output {
                    path_text: format!("stacked/{}", Self::file_name(output)),
                },
                GroupRunState::Failed { reason } => RunDetail::Failure {
                    reason: reason.clone(),
                },
                GroupRunState::Cancelled => RunDetail::Text {
                    text: ProcessingText::CANCELLED_ROW.into(),
                    tone: Tone::Muted,
                },
            }
        }
    }

    /// The "N of M fused" or "M in" text of a row; `fused` is true once the group has fused.
    fn frames_text(wizard: &Wizard, run: &GroupRun, total: usize, fused: bool) -> String {
        if fused {
            ProcessingText::fused_of(wizard.fused_count(run.group), total)
        } else {
            ProcessingText::frames_in(total)
        }
    }

    /// The progress line of a group that is fusing, named after the fusion method.
    fn fusing_detail(wizard: &Wizard, run: &GroupRun) -> RunDetail {
        let method_text = |method: MethodChoice| match method {
            MethodChoice::DepthMap => ProcessingText::METHOD_DEPTH_MAP,
            MethodChoice::Pyramid => ProcessingText::METHOD_PYRAMID,
        };
        let fraction = Self::within(run.progress, FUSE_START, 1.0);
        RunDetail::Progress(ProgressView {
            label: ProcessingText::fusing_with(method_text(wizard.settings().method)),
            value_text: StatusText::percent(fraction),
            fraction,
        })
    }

    /// The counts of excluded and suspect frames the check flagged in a group, from its analysis.
    fn check_summary(run: &GroupRun) -> CheckSummaryView {
        let flagged = |class: FrameClass| {
            run.analysis.as_ref().map_or(0, |analysis| {
                analysis
                    .frames
                    .iter()
                    .filter(|frame| frame.class == class)
                    .count()
            })
        };
        CheckSummaryView {
            label: None,
            excluded_text: ProcessingText::excluded(flagged(FrameClass::Excluded)),
            suspect_text: ProcessingText::suspect(flagged(FrameClass::Suspect)),
        }
    }

    /// One frame of the left-out panel and whether the user put it back (an excluded frame that
    /// is used again counts as a change).
    fn left_out_row(
        frame: &WizardFrame,
        library: &Library,
        planned: &[ItemId],
        refusing: bool,
    ) -> (LeftOutRowView, bool) {
        let class = frame.class.unwrap_or(FrameClass::Suspect);
        let excluded = class == FrameClass::Excluded;
        let position = planned
            .iter()
            .position(|&planned_item| planned_item == frame.item)
            .unwrap_or(0);
        let name = library
            .item(frame.item)
            .map_or_else(String::new, |item| item.file_name.clone());
        let analysis = FrameAnalysis {
            class,
            deciding: frame.deciding.clone(),
            decode_error: frame.decode_error.clone(),
        };
        // Excluded frames start off and can be put back; suspect frames
        // are used and stay so (AD-010).
        let used = !excluded || frame.reincluded;
        let changed = excluded && frame.reincluded;
        let index_label = ProcessingText::frame_number(position + 1);
        let toggle_label = if used {
            ProcessingText::SWITCH_USED
        } else {
            ProcessingText::SWITCH_LEFT_OUT
        };
        (
            LeftOutRowView {
                item: frame.item,
                accessible_label: format!("{index_label} {name}, {}", toggle_label.to_lowercase()),
                name,
                index_label,
                badge: if excluded {
                    Self::chip(ProcessingText::BADGE_EXCLUDED, Tone::Danger)
                } else {
                    Self::chip(ProcessingText::BADGE_SUSPECT, Tone::Warning)
                },
                reason: analysis.plain_reason(),
                warning: (!excluded).then(|| ProcessingText::SUSPECT_WARNING.to_owned()),
                metrics_text: ProcessingText::metrics_line(&frame.deciding),
                used,
                changed,
                enabled: excluded && frame.decode_error.is_none() && !refusing,
                toggle_label: toggle_label.into(),
            },
            changed,
        )
    }
}
