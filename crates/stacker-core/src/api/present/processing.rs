//! The Processing step: batch summary, one row per group, the frames each
//! done group left out and the re-fuse (Wizard AC 11-17).

use super::batch::BatchPresenter;
use super::text::{BatchText, BrowserText, DialogText, ProcessingText, StatusText};
use crate::api::shell::Shell;
use crate::api::view::*;
use crate::library::GroupId;
use crate::outlier::FrameAnalysis;
use crate::outlier::classify::FrameClass;
use crate::session::Session;
use crate::stack::batch::{ALIGN_START, CHECK_START, FUSE_START, GroupRun, GroupRunState};
use crate::stack::settings::MethodChoice;
use crate::wizard::Wizard;
use std::path::Path;

/// What the wizard shows on its Processing step besides the stepper.
pub(super) struct Parts {
    pub body: ProcessingView,
    pub footer: FooterView,
    /// The batch is over (or only a re-fuse still runs): the step is checked
    /// and the header offers Close.
    pub over: bool,
}

pub(super) fn parts(session: &Session, shell: &Shell, home: Option<&Path>) -> Option<Parts> {
    let wizard = session.wizard()?;
    let batch = wizard.batch()?;
    let refusing = |run: &GroupRun| {
        shell.refusing.contains(&run.group) && matches!(run.state, GroupRunState::Fusing)
    };
    let refusing_run = batch.groups.iter().find(|r| refusing(r));
    let over = batch
        .groups
        .iter()
        .all(|r| r.state.is_final() || refusing(r));
    let name = |id: GroupId| {
        wizard
            .groups()
            .iter()
            .find(|g| g.id == id)
            .map_or_else(String::new, |g| g.name.clone())
    };
    let total = batch.groups.len();
    let count =
        |f: &dyn Fn(&GroupRunState) -> bool| batch.groups.iter().filter(|r| f(&r.state)).count();
    let stacked = count(&|s| matches!(s, GroupRunState::Done { .. }));
    let failed = count(&|s| matches!(s, GroupRunState::Failed { .. }));
    let cancelled = count(&|s| matches!(s, GroupRunState::Cancelled));

    let (heading, summary, fraction, tone) = if !over {
        let current = batch
            .groups
            .iter()
            .find(|g| !matches!(g.state, GroupRunState::Queued) && !g.state.is_final())
            .or_else(|| batch.groups.iter().find(|g| !g.state.is_final()));
        let summary = current.map_or_else(String::new, |g| {
            ProcessingText::running_summary(
                stacked,
                total,
                &name(g.group),
                &BatchPresenter::phase_label(&g.state).to_lowercase(),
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
            Some(run) => ProcessingText::refusing_summary(stacked, failed, &name(run.group)),
            None => ProcessingText::finished_summary(stacked, failed),
        };
        (
            ProcessingText::BATCH_FINISHED.to_owned(),
            summary,
            1.0,
            Tone::Success,
        )
    };

    // The first done group that left frames out opens by itself (design.md).
    let first_done = batch
        .groups
        .iter()
        .find(|r| {
            (matches!(r.state, GroupRunState::Done { .. }) || refusing(r))
                && !wizard.flagged_frames(r.group).is_empty()
        })
        .map(|r| r.group);
    let rows = batch
        .groups
        .iter()
        .enumerate()
        .map(|(i, run)| {
            let previous = i.checked_sub(1).map(|p| name(batch.groups[p].group));
            let open_by_default = first_done == Some(run.group);
            row(
                session,
                shell,
                wizard,
                run,
                previous,
                refusing(run),
                open_by_default,
            )
        })
        .collect();

    let output_dir = session
        .current_dir()
        .map(|d| BrowserText::display_path(&d.join("stacked"), home))
        .unwrap_or_default();
    let body = ProcessingView {
        heading,
        summary,
        output_dir,
        fraction,
        tone,
        rows,
    };
    let footer = if let Some(run) = refusing_run {
        FooterView {
            message: Some(MessageView {
                text: ProcessingText::refusing_footer(&name(run.group)),
                tone: Tone::Neutral,
                kind: MessageKind::Busy,
            }),
            buttons: finished_buttons(),
        }
    } else if over {
        FooterView {
            message: None,
            buttons: finished_buttons(),
        }
    } else {
        FooterView {
            message: Some(MessageView {
                text: ProcessingText::LOCKED_FOOTER.into(),
                tone: Tone::Neutral,
                kind: MessageKind::Info,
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
    };
    Some(Parts { body, footer, over })
}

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

fn chip(label: &str, tone: Tone) -> ChipView {
    ChipView {
        label: label.to_owned(),
        tone,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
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
                let at = failed_phase(progress);
                std::array::from_fn(|i| match i.cmp(&at) {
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

fn row(
    session: &Session,
    shell: &Shell,
    wizard: &Wizard,
    run: &GroupRun,
    previous: Option<String>,
    refusing: bool,
    open_by_default: bool,
) -> RunRowView {
    let group = wizard.groups().iter().find(|g| g.id == run.group);
    let title = group.map_or_else(String::new, |g| g.name.clone());
    let planned = wizard.planned_items(run.group);
    let total = planned.len();
    let done = matches!(run.state, GroupRunState::Done { .. });
    let frames_text = if done || refusing {
        ProcessingText::fused_of(wizard.fused_count(run.group), total)
    } else {
        ProcessingText::frames_in(total)
    };
    let chip = if refusing {
        chip(ProcessingText::CHIP_REFUSING, Tone::Accent)
    } else {
        match &run.state {
            GroupRunState::Queued => chip(BatchText::CHIP_QUEUED, Tone::Muted),
            GroupRunState::Aligning => chip(ProcessingText::CHIP_ALIGNING_ROW, Tone::Accent),
            GroupRunState::Checking => chip(BatchText::CHIP_CHECKING, Tone::Accent),
            GroupRunState::Fusing => chip(BatchText::CHIP_FUSING, Tone::Accent),
            GroupRunState::Done { .. } => chip(ProcessingText::CHIP_DONE, Tone::Success),
            GroupRunState::Failed { .. } => chip(ProcessingText::CHIP_FAILED, Tone::Danger),
            GroupRunState::Cancelled => chip(ProcessingText::CHIP_CANCELLED, Tone::Muted),
        }
    };
    let method_text = |m: MethodChoice| match m {
        MethodChoice::DepthMap => ProcessingText::METHOD_DEPTH_MAP,
        MethodChoice::Pyramid => ProcessingText::METHOD_PYRAMID,
    };
    let detail = if refusing {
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
                    |p| ProcessingText::waiting_for(&p),
                ),
                tone: Tone::Muted,
            },
            GroupRunState::Aligning => {
                let f = within(run.progress, ALIGN_START, CHECK_START);
                RunDetail::Progress(ProgressView {
                    label: ProcessingText::ALIGNING_FRAMES.into(),
                    value_text: BrowserText::counter((f * total as f32).round() as usize, total),
                    fraction: f,
                })
            }
            GroupRunState::Checking => {
                let (d, t) = run.checked.map_or((0, 0), |p| (p.done, p.total));
                RunDetail::Progress(ProgressView {
                    label: ProcessingText::CHECKING_FOR_OUTLIERS.into(),
                    value_text: BrowserText::counter(d, t),
                    fraction: within(run.progress, CHECK_START, FUSE_START),
                })
            }
            GroupRunState::Fusing => {
                let f = within(run.progress, FUSE_START, 1.0);
                RunDetail::Progress(ProgressView {
                    label: ProcessingText::fusing_with(method_text(wizard.settings().method)),
                    value_text: StatusText::percent(f),
                    fraction: f,
                })
            }
            GroupRunState::Done { output } => RunDetail::Output {
                path_text: format!("stacked/{}", file_name(output)),
            },
            GroupRunState::Failed { reason } => RunDetail::Failure {
                reason: reason.clone(),
            },
            GroupRunState::Cancelled => RunDetail::Text {
                text: ProcessingText::CANCELLED_ROW.into(),
                tone: Tone::Muted,
            },
        }
    };

    // The frames the check flagged: excluded and suspect, from the analysis.
    let flagged = |class: FrameClass| {
        run.analysis
            .as_ref()
            .map_or(0, |a| a.frames.iter().filter(|f| f.class == class).count())
    };
    let summary = CheckSummaryView {
        label: None,
        excluded_text: ProcessingText::excluded(flagged(FrameClass::Excluded)),
        suspect_text: ProcessingText::suspect(flagged(FrameClass::Suspect)),
    };
    let has_left_out = (done || refusing) && !wizard.flagged_frames(run.group).is_empty();
    let fusing_or_done = done || refusing || matches!(run.state, GroupRunState::Fusing);
    let check_summary = (fusing_or_done && !has_left_out).then(|| CheckSummaryView {
        label: Some(ProcessingText::FRAME_CHECK_LABEL.into()),
        ..summary.clone()
    });
    let left_out = has_left_out.then(|| {
        let toggled = shell.left_out_expanded.contains(&run.group);
        left_out(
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
        phases: phases(&run.state, run.progress, refusing),
        detail,
        check_summary,
        reveal: (done && !refusing).then(|| ActionView {
            label: ProcessingText::SHOW_IN_FOLDER.into(),
            enabled: true,
            tooltip: None,
        }),
        left_out,
    }
}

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
        (GroupRunState::Done { output }, _) => file_name(output),
        (_, Some(kept)) => file_name(&kept.path),
        _ => String::new(),
    };
    let mut changed_any = false;
    let rows = wizard
        .flagged_frames(run.group)
        .into_iter()
        .map(|f| {
            let class = f.class.unwrap_or(FrameClass::Suspect);
            let excluded = class == FrameClass::Excluded;
            let position = planned.iter().position(|&i| i == f.item).unwrap_or(0);
            let name = library
                .item(f.item)
                .map_or_else(String::new, |it| it.file_name.clone());
            let analysis = FrameAnalysis {
                class,
                deciding: f.deciding.clone(),
                decode_error: f.decode_error.clone(),
            };
            // Excluded frames start off and can be put back; suspect frames
            // are used and stay so (AD-010).
            let used = !excluded || f.reincluded;
            let changed = excluded && f.reincluded;
            changed_any |= changed;
            let index_label = ProcessingText::frame_number(position + 1);
            let toggle_label = if used {
                ProcessingText::SWITCH_USED
            } else {
                ProcessingText::SWITCH_LEFT_OUT
            };
            LeftOutRowView {
                item: f.item,
                accessible_label: format!("{index_label} {name}, {}", toggle_label.to_lowercase()),
                name,
                index_label,
                badge: if excluded {
                    chip(ProcessingText::BADGE_EXCLUDED, Tone::Danger)
                } else {
                    chip(ProcessingText::BADGE_SUSPECT, Tone::Warning)
                },
                reason: analysis.plain_reason(),
                warning: (!excluded).then(|| ProcessingText::SUSPECT_WARNING.to_owned()),
                metrics_text: ProcessingText::metrics_line(&f.deciding),
                used,
                changed,
                enabled: excluded && f.decode_error.is_none() && !refusing,
                toggle_label: toggle_label.into(),
            }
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
