//! The batch: groups stacked one after the other, their states and progress.

use super::pipeline::{GroupEvent, GroupJob, GroupRecord, fusion_method, process_group_full};
use super::settings::StackSettings;
use crate::Error;
use crate::jobs::{CancelToken, EventSink};
use crate::library::GroupId;
use crate::outlier::GroupAnalysis;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What finished groups keep for a re-fuse, shared with whoever started the batch.
pub type Records = Arc<Mutex<HashMap<GroupId, GroupRecord>>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupRunState {
    Queued,
    Aligning,
    Fusing,
    Done { output: PathBuf },
    Failed { reason: String },
    Cancelled,
}

impl GroupRunState {
    /// Done, failed or cancelled: the group will not change any more.
    pub fn is_final(&self) -> bool {
        !matches!(
            self,
            GroupRunState::Queued | GroupRunState::Aligning | GroupRunState::Fusing
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupRun {
    pub group: GroupId,
    pub state: GroupRunState,
    /// 0.0 to 1.0 within the group: decoding the frames into the cache is the
    /// first fifth, alignment the next three tenths, fusion the second half.
    pub progress: f32,
    /// Class and deciding metrics of every frame, once the group is classified.
    pub analysis: Option<GroupAnalysis>,
    /// Frames left out of the group because they could not be decoded.
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchEvent {
    State {
        group: GroupId,
        state: GroupRunState,
    },
    Progress {
        group: GroupId,
        progress: f32,
    },
    Note {
        group: GroupId,
        note: String,
    },
    /// The group's frames are classified; the excluded ones are left out.
    Classified {
        group: GroupId,
        analysis: GroupAnalysis,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchState {
    pub groups: Vec<GroupRun>,
}

impl BatchState {
    /// Every group queued, in order.
    pub fn new(groups: &[GroupId]) -> Self {
        Self {
            groups: groups
                .iter()
                .map(|&group| GroupRun {
                    group,
                    state: GroupRunState::Queued,
                    progress: 0.0,
                    analysis: None,
                    notes: Vec::new(),
                })
                .collect(),
        }
    }

    pub fn apply(&mut self, e: BatchEvent) {
        let group = match &e {
            BatchEvent::State { group, .. }
            | BatchEvent::Progress { group, .. }
            | BatchEvent::Note { group, .. }
            | BatchEvent::Classified { group, .. } => *group,
        };
        let Some(run) = self.groups.iter_mut().find(|g| g.group == group) else {
            return;
        };
        match e {
            BatchEvent::State { state, .. } => {
                if matches!(state, GroupRunState::Done { .. }) {
                    run.progress = 1.0;
                }
                run.state = state;
            }
            BatchEvent::Progress { progress, .. } => run.progress = progress.clamp(0.0, 1.0),
            BatchEvent::Note { note, .. } => run.notes.push(note),
            BatchEvent::Classified { analysis, .. } => run.analysis = Some(analysis),
        }
    }

    pub fn finished(&self) -> bool {
        self.groups.iter().all(|g| g.state.is_final())
    }
}

/// Stacks `jobs` in order. A failure is recorded and the next group runs;
/// cancelling stops the running group, leaves no partial file for it and
/// marks it and every later group cancelled. Posts every state change, so
/// the last event of each group is its final state.
pub fn run_batch(
    jobs: Vec<GroupJob>,
    settings: StackSettings,
    sink: Arc<dyn EventSink<BatchEvent>>,
    cancel: CancelToken,
) {
    run_batch_recording(jobs, settings, sink, cancel, None);
}

/// [`run_batch`] that stores what each finished group keeps for a re-fuse in
/// `records`, before the group's `Done` state is posted.
pub fn run_batch_recording(
    jobs: Vec<GroupJob>,
    settings: StackSettings,
    sink: Arc<dyn EventSink<BatchEvent>>,
    cancel: CancelToken,
    records: Option<Records>,
) {
    let state = |group, state| sink.send(BatchEvent::State { group, state });
    for job in &jobs {
        let group = job.group;
        if cancel.is_cancelled() {
            state(group, GroupRunState::Cancelled);
            continue;
        }
        state(group, GroupRunState::Aligning);
        // Progress never falls back.
        let last = Mutex::new((0.0f32, false));
        let on_event = |e: GroupEvent| {
            let (fraction, fusing) = match e {
                GroupEvent::Preparing(p) => (0.2 * p.fraction(), false),
                GroupEvent::Aligning(p) => (0.2 + 0.3 * p.fraction(), false),
                GroupEvent::Fusing(p) => (0.5 + 0.5 * p.fraction(), true),
                GroupEvent::Classified(analysis) => {
                    sink.send(BatchEvent::Classified { group, analysis });
                    return;
                }
                GroupEvent::FrameDropped { name, reason } => {
                    sink.send(BatchEvent::Note {
                        group,
                        note: format!("{name} left out: {reason}"),
                    });
                    return;
                }
                GroupEvent::Cropped(_) => return,
            };
            let Ok(mut last) = last.lock() else { return };
            if fusing && !last.1 {
                last.1 = true;
                state(group, GroupRunState::Fusing);
            }
            if fraction > last.0 {
                last.0 = fraction;
                sink.send(BatchEvent::Progress {
                    group,
                    progress: fraction,
                });
            }
        };
        let method = fusion_method(&settings);
        match process_group_full(job, &settings, &*method, &on_event, &cancel) {
            Ok(done) => {
                if let Some(records) = &records
                    && let Ok(mut r) = records.lock()
                {
                    r.insert(group, done.record);
                }
                state(
                    group,
                    GroupRunState::Done {
                        output: done.output,
                    },
                )
            }
            Err(Error::Cancelled) => state(group, GroupRunState::Cancelled),
            Err(e) => state(
                group,
                GroupRunState::Failed {
                    reason: e.to_string(),
                },
            ),
        }
    }
}
