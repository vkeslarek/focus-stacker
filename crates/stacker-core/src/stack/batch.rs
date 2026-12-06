//! The batch: groups stacked one after the other, their states and progress.

use super::pipeline::{GroupEvent, GroupJob, GroupPipeline, GroupRecord};
use super::settings::StackSettings;
use crate::Error;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::GroupId;
use crate::outlier::GroupAnalysis;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// What finished groups keep for a re-fuse, shared with whoever started the batch.
pub type Records = Arc<Mutex<HashMap<GroupId, GroupRecord>>>;

/// Where alignment starts in a group's 0.0 to 1.0 progress: decoding the frames is the first
/// part, then alignment, the frame check and fusion (the last runs to 1.0).
pub const ALIGN_START: f32 = 0.2;
/// Where the frame check starts in a group's progress, as a fraction of 1.0.
pub const CHECK_START: f32 = 0.4;
/// Where fusion starts in a group's progress, as a fraction of 1.0.
pub const FUSE_START: f32 = 0.5;

/// Where one group stands in the batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupRunState {
    /// Waiting for its turn.
    Queued,
    /// The frames are being decoded and aligned.
    Aligning,
    /// The frames are classified; `GroupRun::checked` counts the pairs.
    Checking,
    /// The frames are being blended.
    Fusing,
    /// The group was stacked.
    Done {
        /// The file that was written.
        output: PathBuf,
    },
    /// The group could not be stacked.
    Failed {
        /// Why the group failed.
        reason: String,
    },
    /// The batch was cancelled before the group finished.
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

/// The state and progress of one group of the batch.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupRun {
    /// The group.
    pub group: GroupId,
    /// Where the group stands.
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

/// A change to the batch state, posted by the worker that stacks the groups.
#[derive(Clone, Debug, PartialEq)]
pub enum BatchEvent {
    /// A group moved to a new state.
    State {
        /// The group the event is about.
        group: GroupId,
        /// The new state of the group.
        state: GroupRunState,
    },
    /// A group's progress changed.
    Progress {
        /// The group the event is about.
        group: GroupId,
        /// The progress of the group, from 0.0 to 1.0.
        progress: f32,
    },
    /// A group has a message to show.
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

/// The state of every group of a batch, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchState {
    /// One entry per group, in batch order.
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

    /// Applies an event to the group it names; an event of an unknown group is ignored.
    pub fn apply(&mut self, event: BatchEvent) {
        let group = match &event {
            BatchEvent::State { group, .. }
            | BatchEvent::Progress { group, .. }
            | BatchEvent::Note { group, .. }
            | BatchEvent::Checked { group, .. }
            | BatchEvent::Classified { group, .. } => *group,
        };
        let Some(run) = self.groups.iter_mut().find(|entry| entry.group == group) else {
            return;
        };
        match event {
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

    /// Whether every group has reached a final state.
    pub fn finished(&self) -> bool {
        self.groups.iter().all(|entry| entry.state.is_final())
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
            GroupEvent::Preparing(progress) => {
                (ALIGN_START * progress.fraction(), GroupRunState::Aligning)
            }
            GroupEvent::Aligning(progress) => (
                ALIGN_START + (CHECK_START - ALIGN_START) * progress.fraction(),
                GroupRunState::Aligning,
            ),
            GroupEvent::Checking(progress) => {
                sink.send(BatchEvent::Checked { group, progress });
                (
                    CHECK_START + (FUSE_START - CHECK_START) * progress.fraction(),
                    GroupRunState::Checking,
                )
            }
            GroupEvent::Fusing(progress) => (
                FUSE_START + (1.0 - FUSE_START) * progress.fraction(),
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
        // A poisoned lock still holds a valid pair: keep reporting.
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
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
        let on_event = |event_failure: GroupEvent| reporter.report(event_failure);
        let method = GroupPipeline::fusion_method(&self.settings);
        match GroupPipeline::process_full(job, &self.settings, &*method, &on_event, &self.cancel) {
            Ok(done) => {
                if let Some(records) = &self.records {
                    // A poisoned map is still a valid map: keep the record.
                    records
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(group, done.record);
                }
                self.post_state(
                    group,
                    GroupRunState::Done {
                        output: done.output,
                    },
                )
            }
            Err(Error::Cancelled) => self.post_state(group, GroupRunState::Cancelled),
            Err(event_failure) => self.post_state(
                group,
                GroupRunState::Failed {
                    reason: event_failure.to_string(),
                },
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Progress still reaches the sink after the reporter's lock was poisoned.
    #[test]
    fn reporting_continues_after_a_panic_held_the_lock() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = events.clone();
        let sink: Arc<dyn EventSink<BatchEvent>> =
            Arc::new(move |event: BatchEvent| sink_events.lock().unwrap().push(event));
        let batch = Batch::new(
            Vec::new(),
            StackSettings::default(),
            sink,
            CancelToken::new(),
        );
        let reporter = GroupReporter {
            batch: &batch,
            group: GroupId(1),
            last: Mutex::new((0.0, GroupRunState::Aligning)),
        };
        std::thread::scope(|scope| {
            let _ = scope
                .spawn(|| {
                    let _guard = reporter.last.lock().unwrap();
                    panic!("poison the lock");
                })
                .join();
        });
        assert!(reporter.last.is_poisoned());
        reporter.report(GroupEvent::Fusing(Progress::new(1, 2)));
        let events = events.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|event| matches!(event, BatchEvent::Progress { .. })),
            "{events:?}"
        );
    }
}
