//! The batch: groups stacked one after the other, their states and progress.

use super::pipeline::{GroupEvent, GroupJob, GroupPipeline, GroupRecord};
use super::settings::StackSettings;
use crate::Error;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::GroupId;
use crate::outlier::GroupAnalysis;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What finished groups keep for a re-fuse, shared with whoever started the batch.
pub type Records = Arc<Mutex<HashMap<GroupId, GroupRecord>>>;

/// Where each phase starts in a group's 0.0 to 1.0 progress: decoding the
/// frames, alignment, the frame check and fusion (the last runs to 1.0).
pub const ALIGN_START: f32 = 0.2;
pub const CHECK_START: f32 = 0.4;
pub const FUSE_START: f32 = 0.5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupRunState {
    Queued,
    Aligning,
    /// The frames are classified; `GroupRun::checked` counts the pairs.
    Checking,
    Fusing,
    Done {
        /// The file that was written.
        output: PathBuf,
    },
    Failed {
        /// Why the group failed.
        reason: String,
    },
    Cancelled,
}

impl GroupRunState {
    /// Done, failed or cancelled: the group will not change any more.
    pub fn is_final(&self) -> bool {
        !matches!(
            self,
            GroupRunState::Queued
                | GroupRunState::Aligning
                | GroupRunState::Checking
                | GroupRunState::Fusing
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupRun {
    pub group: GroupId,
    pub state: GroupRunState,
    /// 0.0 to 1.0 within the group: decoding the frames into the cache is the
    /// first fifth, alignment the next fifth, the frame check a tenth, fusion
    /// the second half.
    pub progress: f32,
    /// Neighbour pairs measured so far while the group is checked.
    pub checked: Option<Progress>,
    /// Class and deciding metrics of every frame, once the group is classified.
    pub analysis: Option<GroupAnalysis>,
    /// Frames left out of the group because they could not be decoded.
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BatchEvent {
    State {
        /// The group the event is about.
        group: GroupId,
        /// The new state of the group.
        state: GroupRunState,
    },
    Progress {
        /// The group the event is about.
        group: GroupId,
        /// The progress of the group, from 0.0 to 1.0.
        progress: f32,
    },
    Note {
        /// The group the event is about.
        group: GroupId,
        /// A message to show with the group.
        note: String,
    },
    /// The pairs the frame check has measured.
    Checked {
        /// The group the event is about.
        group: GroupId,
        /// How many neighbour pairs the frame check has measured of the total.
        progress: Progress,
    },
    /// The group's frames are classified; the excluded ones are left out.
    Classified {
        /// The group the event is about.
        group: GroupId,
        /// The classification of the frames of the group.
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
                    checked: None,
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
            | BatchEvent::Checked { group, .. }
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
            BatchEvent::Checked { progress, .. } => run.checked = Some(progress),
            BatchEvent::Note { note, .. } => run.notes.push(note),
            BatchEvent::Classified { analysis, .. } => run.analysis = Some(analysis),
        }
    }

    pub fn finished(&self) -> bool {
        self.groups.iter().all(|g| g.state.is_final())
    }
}

/// The groups of a batch, stacked one after the other.
pub struct Batch {
    jobs: Vec<GroupJob>,
    settings: StackSettings,
    sink: Arc<dyn EventSink<BatchEvent>>,
    cancel: CancelToken,
    /// Where each finished group's re-fuse record goes, when asked for.
    records: Option<Records>,
}

/// Turns the events of one running group into the batch's states and progress.
struct GroupReporter<'a> {
    batch: &'a Batch,
    group: GroupId,
    /// The highest fraction and the phase posted so far; progress never falls back.
    last: Mutex<(f32, GroupRunState)>,
}

impl GroupReporter<'_> {
    /// The group's fraction (0.0 to 1.0) and phase after `event`; `None` for an
    /// event that moves neither (it may still post its own batch event).
    fn phase_of(&self, event: GroupEvent) -> Option<(f32, GroupRunState)> {
        let (group, sink) = (self.group, &self.batch.sink);
        Some(match event {
            GroupEvent::Preparing(p) => (ALIGN_START * p.fraction(), GroupRunState::Aligning),
            GroupEvent::Aligning(p) => (
                ALIGN_START + (CHECK_START - ALIGN_START) * p.fraction(),
                GroupRunState::Aligning,
            ),
            GroupEvent::Checking(p) => {
                sink.send(BatchEvent::Checked { group, progress: p });
                (
                    CHECK_START + (FUSE_START - CHECK_START) * p.fraction(),
                    GroupRunState::Checking,
                )
            }
            GroupEvent::Fusing(p) => (
                FUSE_START + (1.0 - FUSE_START) * p.fraction(),
                GroupRunState::Fusing,
            ),
            GroupEvent::Classified(analysis) => {
                sink.send(BatchEvent::Classified { group, analysis });
                return None;
            }
            GroupEvent::FrameDropped { name, reason } => {
                sink.send(BatchEvent::Note {
                    group,
                    note: format!("{name} left out: {reason}"),
                });
                return None;
            }
            GroupEvent::Cropped(_) => return None,
        })
    }

    /// Posts the state and progress changes that `event` brings.
    fn report(&self, event: GroupEvent) {
        let Some((fraction, phase)) = self.phase_of(event) else {
            return;
        };
        let group = self.group;
        let Ok(mut last) = self.last.lock() else {
            return;
        };
        if phase != last.1 {
            last.1 = phase.clone();
            self.batch.post_state(group, phase);
        }
        if fraction > last.0 {
            last.0 = fraction;
            self.batch.sink.send(BatchEvent::Progress {
                group,
                progress: fraction,
            });
        }
    }
}

impl Batch {
    /// A batch of `jobs`, stacked with `settings`, posting to `sink` and
    /// stopped by `cancel`.
    pub fn new(
        jobs: Vec<GroupJob>,
        settings: StackSettings,
        sink: Arc<dyn EventSink<BatchEvent>>,
        cancel: CancelToken,
    ) -> Self {
        Self {
            jobs,
            settings,
            sink,
            cancel,
            records: None,
        }
    }

    /// Stores what each finished group keeps for a re-fuse in `records`,
    /// before the group's `Done` state is posted.
    pub fn recording(mut self, records: Records) -> Self {
        self.records = Some(records);
        self
    }

    /// Posts `state` as the new state of `group`.
    fn post_state(&self, group: GroupId, state: GroupRunState) {
        self.sink.send(BatchEvent::State { group, state });
    }

    /// Stacks the jobs in order. A failure is recorded and the next group runs;
    /// cancelling stops the running group, leaves no partial file for it and
    /// marks it and every later group cancelled. Posts every state change, so
    /// the last event of each group is its final state.
    pub fn run(&self) {
        for job in &self.jobs {
            self.run_group(job);
        }
    }

    /// Stacks one group and posts its final state.
    fn run_group(&self, job: &GroupJob) {
        let group = job.group;
        if self.cancel.is_cancelled() {
            self.post_state(group, GroupRunState::Cancelled);
            return;
        }
        self.post_state(group, GroupRunState::Aligning);
        let reporter = GroupReporter {
            batch: self,
            group,
            last: Mutex::new((0.0f32, GroupRunState::Aligning)),
        };
        let on_event = |e: GroupEvent| reporter.report(e);
        let method = GroupPipeline::fusion_method(&self.settings);
        match GroupPipeline::process_full(job, &self.settings, &*method, &on_event, &self.cancel) {
            Ok(done) => {
                if let Some(records) = &self.records
                    && let Ok(mut r) = records.lock()
                {
                    r.insert(group, done.record);
                }
                self.post_state(
                    group,
                    GroupRunState::Done {
                        output: done.output,
                    },
                )
            }
            Err(Error::Cancelled) => self.post_state(group, GroupRunState::Cancelled),
            Err(e) => self.post_state(
                group,
                GroupRunState::Failed {
                    reason: e.to_string(),
                },
            ),
        }
    }
}
