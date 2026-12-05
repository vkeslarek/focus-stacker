//! The batch state machine and runner on synthetic TIFF groups (STK-01, STK-04).

use stacker_core::io::raster::decode_raster;
use stacker_core::jobs::{CancelToken, EventSink};
use stacker_core::library::GroupId;
use stacker_core::stack::batch::{BatchEvent, BatchState, GroupRunState};
use stacker_core_fixtures::{FusionRun, GroupJobBuilder, SyntheticBracket, TemporaryFolder};
use std::sync::{Arc, Mutex};

/// Collects every event; `on_event` runs after each, for tests that react.
struct Recorder {
    events: Mutex<Vec<BatchEvent>>,
    on_event: Box<dyn Fn(&BatchEvent) + Send + Sync>,
}

impl Recorder {
    fn new(on_event: impl Fn(&BatchEvent) + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            events: Mutex::new(Vec::new()),
            on_event: Box::new(on_event),
        })
    }

    fn state(&self, groups: &[GroupId]) -> BatchState {
        let mut state = BatchState::new(groups);
        for e in self.events.lock().unwrap().iter() {
            state.apply(e.clone());
        }
        state
    }
}

impl EventSink<BatchEvent> for Recorder {
    fn send(&self, e: BatchEvent) {
        (self.on_event)(&e);
        self.events.lock().unwrap().push(e);
    }
}

fn kind(s: &GroupRunState) -> &'static str {
    match s {
        GroupRunState::Queued => "queued",
        GroupRunState::Aligning => "aligning",
        GroupRunState::Checking => "checking",
        GroupRunState::Fusing => "fusing",
        GroupRunState::Done { .. } => "done",
        GroupRunState::Failed { .. } => "failed",
        GroupRunState::Cancelled => "cancelled",
    }
}

#[test]
fn batch_reports_state_and_progress_per_group() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("batch_states");
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &dir, "a_", &SyntheticBracket::from_seed(3)),
        GroupJobBuilder::for_stack(2, &dir, "b_", &SyntheticBracket::from_seed(4)),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let rec = Recorder::new(|_| {});
    GroupJobBuilder::run_batch(jobs, &rec, CancelToken::new());

    // Replay the events and watch each group.
    let mut state = BatchState::new(&ids);
    let mut seen: Vec<Vec<&'static str>> = vec![vec!["queued"], vec!["queued"]];
    let mut progress: Vec<Vec<f32>> = vec![vec![], vec![]];
    for e in rec.events.lock().unwrap().iter() {
        state.apply(e.clone());
        for (i, g) in state.groups.iter().enumerate() {
            let k = kind(&g.state);
            if seen[i].last() != Some(&k) {
                seen[i].push(k);
            }
            progress[i].push(g.progress);
        }
    }
    for i in 0..2 {
        assert_eq!(
            seen[i],
            vec!["queued", "aligning", "checking", "fusing", "done"],
            "group {i}"
        );
        assert!(progress[i].iter().all(|p| (0.0..=1.0).contains(p)));
        assert!(
            progress[i].windows(2).all(|w| w[0] <= w[1]),
            "progress never falls: {:?}",
            progress[i]
        );
        assert!(
            progress[i].iter().any(|&p| p > 0.0 && p < 1.0),
            "progress is reported inside the group"
        );
        assert_eq!(*progress[i].last().unwrap(), 1.0);
    }
    // One at a time: group 2 stays queued until group 1 is final.
    let first_done = rec
        .events
        .lock()
        .unwrap()
        .iter()
        .position(|e| matches!(e, BatchEvent::State { group, state: GroupRunState::Done { .. } } if *group == ids[0]))
        .unwrap();
    assert!(
        rec.events.lock().unwrap()[..first_done]
            .iter()
            .all(|e| !matches!(e, BatchEvent::State { group, .. } | BatchEvent::Progress { group, .. } if *group == ids[1])),
        "group 2 is untouched while group 1 runs"
    );
    assert!(state.finished());
}

/// Stack AC 10 as amended (AD-009): a "checking frames" state between
/// aligning and fusing, with its own count of neighbour pairs.
#[test]
fn batch_reports_checking_state_with_pair_count() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("batch_checking");
    let jobs = vec![GroupJobBuilder::for_stack(
        1,
        &dir,
        "a_",
        &SyntheticBracket::from_seed(3),
    )];
    let rec = Recorder::new(|_| {});
    GroupJobBuilder::run_batch(jobs, &rec, CancelToken::new());
    let events = rec.events.lock().unwrap().clone();

    // Four frames make three neighbour pairs: 0/3 first, then 1/3, 2/3, 3/3.
    let counts: Vec<(usize, usize)> = events
        .iter()
        .filter_map(|e| match e {
            BatchEvent::Checked { progress, .. } => Some((progress.done, progress.total)),
            _ => None,
        })
        .collect();
    assert_eq!(counts, [(0, 3), (1, 3), (2, 3), (3, 3)]);

    // The state is Checking after the first count and before fusing starts.
    let at = |f: &dyn Fn(&BatchEvent) -> bool| events.iter().position(f).unwrap();
    let aligning = at(&|e| {
        matches!(
            e,
            BatchEvent::State {
                state: GroupRunState::Aligning,
                ..
            }
        )
    });
    let checking = at(&|e| {
        matches!(
            e,
            BatchEvent::State {
                state: GroupRunState::Checking,
                ..
            }
        )
    });
    let fusing = at(&|e| {
        matches!(
            e,
            BatchEvent::State {
                state: GroupRunState::Fusing,
                ..
            }
        )
    });
    let last_count = events
        .iter()
        .rposition(|e| matches!(e, BatchEvent::Checked { .. }))
        .unwrap();
    assert!(aligning < checking && checking < fusing);
    assert!(last_count < fusing, "the pairs are counted before fusing");

    // Replayed, the run keeps the count and is not final while checking.
    let mut state = BatchState::new(&[GroupId(1)]);
    for e in &events[..=checking] {
        state.apply(e.clone());
    }
    assert!(!state.groups[0].state.is_final());
    for e in &events[checking + 1..] {
        state.apply(e.clone());
    }
    assert_eq!(
        state.groups[0].checked.map(|p| (p.done, p.total)),
        Some((3, 3))
    );
    assert!(state.finished());
}

#[test]
fn batch_writes_one_tiff_per_group() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("batch_two");
    let (s1, s2) = (
        SyntheticBracket::from_seed(3),
        SyntheticBracket::from_seed(4),
    );
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &dir, "a_", &s1),
        GroupJobBuilder::for_stack(2, &dir, "b_", &s2),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let rec = Recorder::new(|_| {});
    GroupJobBuilder::run_batch(jobs, &rec, CancelToken::new());
    let state = rec.state(&ids);
    assert_eq!(
        TemporaryFolder::stacked_outputs(&dir),
        vec!["a_00_stack.tif".to_string(), "b_00_stack.tif".to_string()]
    );
    for (run, truth) in state.groups.iter().zip([&s1, &s2]) {
        let GroupRunState::Done { output } = &run.state else {
            panic!("group {:?} is {:?}", run.group, run.state);
        };
        let out = decode_raster(output).unwrap();
        let db = FusionRun::best_psnr_in(
            &FusionRun::truth_as_decoded(&truth.ground_truth, &dir),
            &out,
        );
        assert!(db >= 35.0, "group {:?}: PSNR {db:.1} dB", run.group);
    }
}

#[test]
fn cancel_stops_batch_without_partial_tiff() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("batch_cancel");
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &dir, "a_", &SyntheticBracket::from_seed(3)),
        GroupJobBuilder::for_stack(2, &dir, "b_", &SyntheticBracket::from_seed(4)),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    // Cancel during the first group, once it reports progress.
    let rec = Recorder::new(move |e| {
        if matches!(e, BatchEvent::Progress { .. }) {
            trigger.cancel();
        }
    });
    GroupJobBuilder::run_batch(jobs, &rec, cancel);
    let state = rec.state(&ids);
    assert_eq!(state.groups[0].state, GroupRunState::Cancelled);
    assert_eq!(state.groups[1].state, GroupRunState::Cancelled);
    assert!(state.finished());
    assert!(
        TemporaryFolder::stacked_outputs(&dir).is_empty(),
        "{:?}",
        TemporaryFolder::stacked_outputs(&dir)
    );
}

#[test]
fn failed_group_records_reason_and_batch_continues() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir1 = TemporaryFolder::create("batch_fail_1");
    let dir2 = TemporaryFolder::create("batch_fail_2");
    // The first group cannot create its output directory.
    std::fs::write(dir1.join("stacked"), b"in the way").unwrap();
    let jobs = vec![
        GroupJobBuilder::for_stack(1, &dir1, "a_", &SyntheticBracket::from_seed(3)),
        GroupJobBuilder::for_stack(2, &dir2, "b_", &SyntheticBracket::from_seed(4)),
    ];
    let ids = [GroupId(1), GroupId(2)];
    let rec = Recorder::new(|_| {});
    GroupJobBuilder::run_batch(jobs, &rec, CancelToken::new());
    let state = rec.state(&ids);
    match &state.groups[0].state {
        GroupRunState::Failed { reason } => assert!(!reason.is_empty()),
        other => panic!("group 1 is {other:?}"),
    }
    assert!(matches!(state.groups[1].state, GroupRunState::Done { .. }));
    assert_eq!(
        TemporaryFolder::stacked_outputs(&dir2),
        vec!["b_00_stack.tif".to_string()]
    );
}
