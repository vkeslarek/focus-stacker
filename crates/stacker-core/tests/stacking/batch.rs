//! The batch state machine and runner on synthetic TIFF groups (STK-01, STK-04).

use stacker_core::io::raster::RasterDecoder;
use stacker_core::jobs::{CancelToken, EventSink};
use stacker_core::library::GroupId;
use stacker_core::stack::batch::{Batch, BatchEvent, BatchState, GroupRunState, Records};
use stacker_core::stack::pipeline::GroupJob;
use stacker_core::stack::settings::StackSettings;
use stacker_core_fixtures::{FusionRun, GroupJobBuilder, SyntheticBracket, TemporaryFolder};
use std::sync::{Arc, Mutex, PoisonError};

/// Collects every event; `on_event` runs after each, for tests that react.
struct Recorder {
    events: Mutex<Vec<BatchEvent>>,
    on_event: Box<dyn Fn(&BatchEvent) + Send + Sync>,
}

impl Recorder {
    /// Builds a recorder whose `on_event` callback runs after each recorded event.
    fn new(on_event: impl Fn(&BatchEvent) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            events: Mutex::new(Vec::new()),
            on_event: Box::new(on_event),
        })
    }

    /// The name of the phase `state` is in.
    fn state_name(state: &GroupRunState) -> &'static str {
        match state {
            GroupRunState::Queued => "queued",
            GroupRunState::Aligning => "aligning",
            GroupRunState::Checking => "checking",
            GroupRunState::Fusing => "fusing",
            GroupRunState::Done { .. } => "done",
            GroupRunState::Failed { .. } => "failed",
            GroupRunState::Cancelled => "cancelled",
        }
    }

    /// Runs `jobs` as a batch with the default settings, recording its events here; `cancel`
    /// stops it.
    fn run_batch(self: &Arc<Self>, jobs: Vec<GroupJob>, cancel: CancelToken) {
        Batch::new(jobs, StackSettings::default(), self.clone(), cancel).run();
    }

    /// The batch state after replaying the recorded events for `groups`.
    fn state(&self, groups: &[GroupId]) -> BatchState {
        let mut state = BatchState::new(groups);
        for event in self.events.lock().unwrap().iter() {
            state.apply(event.clone());
        }
        state
    }
}

impl EventSink<BatchEvent> for Recorder {
    fn send(&self, event: BatchEvent) {
        (self.on_event)(&event);
        self.events.lock().unwrap().push(event);
    }
}

/// Each group of a batch goes queued, aligning, checking, fusing and done, with progress between 0 and 1 that never falls and ends at 1, and group 2 stays untouched until group 1 is final.
#[test]
fn batch_reports_state_and_progress_per_group() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("batch_states");
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &directory, "a_", &SyntheticBracket::from_seed(3)),
        GroupJobBuilder::for_stack(2, &directory, "b_", &SyntheticBracket::from_seed(4)),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let recorder = Recorder::new(|_| {});
    recorder.run_batch(jobs, CancelToken::new());

    // Replay the events and watch each group.
    let mut state = BatchState::new(&ids);
    let mut seen: Vec<Vec<&'static str>> = vec![vec!["queued"], vec!["queued"]];
    let mut progress: Vec<Vec<f32>> = vec![vec![], vec![]];
    for event in recorder.events.lock().unwrap().iter() {
        state.apply(event.clone());
        for (group_index, run) in state.groups.iter().enumerate() {
            let name = Recorder::state_name(&run.state);
            if seen[group_index].last() != Some(&name) {
                seen[group_index].push(name);
            }
            progress[group_index].push(run.progress);
        }
    }
    for group_index in 0..2 {
        assert_eq!(
            seen[group_index],
            vec!["queued", "aligning", "checking", "fusing", "done"],
            "group {group_index}"
        );
        assert!(
            progress[group_index]
                .iter()
                .all(|value| (0.0..=1.0).contains(value))
        );
        assert!(
            progress[group_index]
                .windows(2)
                .all(|pair| pair[0] <= pair[1]),
            "progress never falls: {:?}",
            progress[group_index]
        );
        assert!(
            progress[group_index]
                .iter()
                .any(|&value| value > 0.0 && value < 1.0),
            "progress is reported inside the group"
        );
        assert_eq!(*progress[group_index].last().unwrap(), 1.0);
    }
    // One at a time: group 2 stays queued until group 1 is final.
    let first_done = recorder
        .events
        .lock()
        .unwrap()
        .iter()
        .position(|event| matches!(event, BatchEvent::State { group, state: GroupRunState::Done { .. } } if *group == ids[0]))
        .unwrap();
    assert!(
        recorder.events.lock().unwrap()[..first_done]
            .iter()
            .all(|event| !matches!(event, BatchEvent::State { group, .. } | BatchEvent::Progress { group, .. } if *group == ids[1])),
        "group 2 is untouched while group 1 runs"
    );
    assert!(state.finished());
}

/// Stack AC 10 as amended (AD-009): a "checking frames" state between
/// aligning and fusing, with its own count of neighbour pairs.
#[test]
fn batch_reports_checking_state_with_pair_count() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("batch_checking");
    let jobs = vec![GroupJobBuilder::for_stack(
        1,
        &directory,
        "a_",
        &SyntheticBracket::from_seed(3),
    )];
    let recorder = Recorder::new(|_| {});
    recorder.run_batch(jobs, CancelToken::new());
    let events = recorder.events.lock().unwrap().clone();

    // Four frames make three neighbour pairs: 0/3 first, then 1/3, 2/3, 3/3.
    let counts: Vec<(usize, usize)> = events
        .iter()
        .filter_map(|event| match event {
            BatchEvent::Checked { progress, .. } => Some((progress.done, progress.total)),
            _ => None,
        })
        .collect();
    assert_eq!(counts, [(0, 3), (1, 3), (2, 3), (3, 3)]);

    // The state is Checking after the first count and before fusing starts.
    let at = |condition: &dyn Fn(&BatchEvent) -> bool| events.iter().position(condition).unwrap();
    let aligning = at(&|event| {
        matches!(
            event,
            BatchEvent::State {
                state: GroupRunState::Aligning,
                ..
            }
        )
    });
    let checking = at(&|event| {
        matches!(
            event,
            BatchEvent::State {
                state: GroupRunState::Checking,
                ..
            }
        )
    });
    let fusing = at(&|event| {
        matches!(
            event,
            BatchEvent::State {
                state: GroupRunState::Fusing,
                ..
            }
        )
    });
    let last_count = events
        .iter()
        .rposition(|event| matches!(event, BatchEvent::Checked { .. }))
        .unwrap();
    assert!(aligning < checking && checking < fusing);
    assert!(last_count < fusing, "the pairs are counted before fusing");

    // Replayed, the run keeps the count and is not final while checking.
    let mut state = BatchState::new(&[GroupId(1)]);
    for event in &events[..=checking] {
        state.apply(event.clone());
    }
    assert!(!state.groups[0].state.is_final());
    for event in &events[checking + 1..] {
        state.apply(event.clone());
    }
    assert_eq!(
        state.groups[0]
            .checked
            .map(|checked| (checked.done, checked.total)),
        Some((3, 3))
    );
    assert!(state.finished());
}

/// A batch writes one TIFF per group, named after the first frame, and each matches its ground truth with a PSNR of at least 35 dB.
#[test]
fn batch_writes_one_tiff_per_group() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("batch_two");
    let (first_stack, second_stack) = (
        SyntheticBracket::from_seed(3),
        SyntheticBracket::from_seed(4),
    );
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &directory, "a_", &first_stack),
        GroupJobBuilder::for_stack(2, &directory, "b_", &second_stack),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let recorder = Recorder::new(|_| {});
    recorder.run_batch(jobs, CancelToken::new());
    let state = recorder.state(&ids);
    assert_eq!(
        TemporaryFolder::stacked_outputs(&directory),
        vec!["a_00_stack.tif".to_string(), "b_00_stack.tif".to_string()]
    );
    for (run, truth) in state.groups.iter().zip([&first_stack, &second_stack]) {
        let GroupRunState::Done { output } = &run.state else {
            panic!("group {:?} is {:?}", run.group, run.state);
        };
        let out = RasterDecoder::decode(output).unwrap();
        let peak_ratio = FusionRun::best_psnr_in(
            &FusionRun::truth_as_decoded(&truth.ground_truth, &directory),
            &out,
        );
        assert!(
            peak_ratio >= 35.0,
            "group {:?}: PSNR {peak_ratio:.1} dB",
            run.group
        );
    }
}

/// Cancelling a batch during the first group leaves every group cancelled and writes no TIFF and no partial file.
#[test]
fn cancel_stops_batch_without_partial_tiff() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("batch_cancel");
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &directory, "a_", &SyntheticBracket::from_seed(3)),
        GroupJobBuilder::for_stack(2, &directory, "b_", &SyntheticBracket::from_seed(4)),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    // Cancel during the first group, once it reports progress.
    let recorder = Recorder::new(move |event| {
        if matches!(event, BatchEvent::Progress { .. }) {
            trigger.cancel();
        }
    });
    recorder.run_batch(jobs, cancel);
    let state = recorder.state(&ids);
    assert_eq!(state.groups[0].state, GroupRunState::Cancelled);
    assert_eq!(state.groups[1].state, GroupRunState::Cancelled);
    assert!(state.finished());
    assert!(
        TemporaryFolder::stacked_outputs(&directory).is_empty(),
        "{:?}",
        TemporaryFolder::stacked_outputs(&directory)
    );
}

/// A group that cannot create its output folder is recorded as failed with a reason, and the batch still stacks the next group.
#[test]
fn failed_group_records_reason_and_batch_continues() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let first_directory = TemporaryFolder::create("batch_fail_1");
    let second_directory = TemporaryFolder::create("batch_fail_2");
    // The first group cannot create its output directory.
    std::fs::write(first_directory.join("stacked"), b"in the way").unwrap();
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &first_directory, "a_", &SyntheticBracket::from_seed(3)),
        GroupJobBuilder::for_stack(2, &second_directory, "b_", &SyntheticBracket::from_seed(4)),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let recorder = Recorder::new(|_| {});
    recorder.run_batch(jobs, CancelToken::new());
    let state = recorder.state(&ids);
    match &state.groups[0].state {
        GroupRunState::Failed { reason } => assert!(!reason.is_empty()),
        other => panic!("group 1 is {other:?}"),
    }
    assert!(matches!(state.groups[1].state, GroupRunState::Done { .. }));
    assert_eq!(
        TemporaryFolder::stacked_outputs(&second_directory),
        vec!["b_00_stack.tif".to_string()]
    );
}

/// A re-fuse record is kept even when the records lock was poisoned by a panic elsewhere.
#[test]
fn batch_keeps_the_record_after_a_panic_held_the_records_lock() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("batch_poisoned_records");
    let jobs = vec![GroupJobBuilder::for_stack(
        1,
        &directory,
        "a_",
        &SyntheticBracket::from_seed(3),
    )];
    let records = Records::default();
    let records_clone = records.clone();
    let _ = std::thread::spawn(move || {
        let _guard = records_clone.lock().unwrap();
        panic!("a panic while the records are locked");
    })
    .join();
    assert!(records.is_poisoned());
    let recorder = Recorder::new(|_| {});
    Batch::new(jobs, StackSettings::default(), recorder, CancelToken::new())
        .recording(records.clone())
        .run();
    let kept = records.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(kept.contains_key(&GroupId(1)), "the record is lost");
}
