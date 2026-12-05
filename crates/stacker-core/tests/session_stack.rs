//! The session's wizard and batch on synthetic TIFF stacks written to temp
//! directories (STK-01, WIZ-01, EDIT-01).

mod common;

use common::{best_psnr_in, temp_dir, truth_as_decoded, write_group_files};
use stacker_core::image::Size;
use stacker_core::io::meta::FrameMeta;
use stacker_core::io::raster::decode_raster;
use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::library::{EditError, EditOp, GroupId, ItemId, ItemState};
use stacker_core::session::{NavOutcome, Session, SessionError};
use stacker_core::stack::batch::GroupRunState;
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack};
use stacker_core::testkit::tiffcheck::read_tags;
use stacker_core::wizard::Step;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const SIZE: Size = Size {
    width: 800,
    height: 600,
};

fn stack(seed: u64) -> SynthStack {
    build_stack(&StackSpec {
        size: SIZE,
        frames: 4,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 1.2,
        transforms: vec![],
        seed,
    })
}

/// Two stacks of different scenes, built once for all tests.
fn stacks() -> &'static (SynthStack, SynthStack) {
    static STACKS: OnceLock<(SynthStack, SynthStack)> = OnceLock::new();
    STACKS.get_or_init(|| (stack(3), stack(4)))
}

/// A directory with the frames `a_00..a_03` and `b_00..b_03`, opened in a
/// session with both brackets grouped by hand: Group 1 is `a_`, Group 2 `b_`.
fn session_with_two_groups(name: &str) -> (Session, PathBuf) {
    let dir = temp_dir(name);
    write_group_files(&stacks().0, &dir, "a_", 1_000);
    write_group_files(&stacks().1, &dir, "b_", 5_000);
    let mut s = Session::new(Arc::new(|| {}));
    assert_eq!(s.open_dir(&dir), NavOutcome::Opened);
    pump_until(&mut s, "thumbnails", |s| {
        s.library()
            .items()
            .iter()
            .all(|i| !matches!(i.state, ItemState::Pending))
    });
    for prefix in ["a_", "b_"] {
        let items = items_named(&s, prefix);
        s.edit(EditOp::CreateGroup { items }).unwrap();
    }
    (s, dir)
}

fn items_named(s: &Session, prefix: &str) -> Vec<ItemId> {
    s.library()
        .items()
        .iter()
        .filter(|i| i.file_name.starts_with(prefix))
        .map(|i| i.id)
        .collect()
}

/// Pumps until `done` holds; fails after 120 s.
fn pump_until(s: &mut Session, what: &str, mut done: impl FnMut(&Session) -> bool) {
    let start = Instant::now();
    while !done(s) {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "timeout: {what}"
        );
        s.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_batch_finished(s: &mut Session) {
    pump_until(s, "batch", |s| {
        s.wizard().unwrap().batch().unwrap().finished()
    });
}

/// Selects both groups, opens the wizard and goes through Frames and Method
/// to the start.
fn start_both(s: &mut Session) {
    for g in [GroupId(1), GroupId(2)] {
        s.select_group(g, true);
    }
    s.open_wizard().unwrap();
    let w = s.wizard_mut().unwrap();
    w.next().unwrap();
    s.start_processing().unwrap();
}

fn group_snapshot(s: &Session) -> Vec<(GroupId, String, Vec<ItemId>)> {
    s.library()
        .groups()
        .iter()
        .map(|g| (g.id, g.name.clone(), g.members.clone()))
        .collect()
}

#[test]
fn open_wizard_covers_selected_groups() {
    let (mut s, _dir) = session_with_two_groups("sess_stack_open");
    // Nothing selected: refused.
    assert_eq!(s.open_wizard(), Err(SessionError::NoGroupSelected));
    assert!(s.wizard().is_none());
    // Only Group 2 selected.
    s.select_group(GroupId(2), true);
    s.open_wizard().unwrap();
    let w = s.wizard().unwrap();
    assert_eq!(w.step(), Step::Frames);
    assert_eq!(w.groups().len(), 1);
    assert_eq!(w.groups()[0].id, GroupId(2));
    assert_eq!(w.groups()[0].name, "Group 2");
    let items: Vec<ItemId> = w.groups()[0].frames.iter().map(|f| f.item).collect();
    assert_eq!(items, items_named(&s, "b_"));
    // A second wizard cannot open over the first.
    assert_eq!(s.open_wizard(), Err(SessionError::WizardOpen));
}

/// Records every decode a source performs.
struct Recording {
    inner: FileSource,
    log: Arc<Mutex<Vec<(String, bool)>>>,
}

impl FrameSource for Recording {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn meta(&self) -> stacker_core::Result<FrameMeta> {
        self.inner.meta()
    }

    fn decode(&self, half_size: bool) -> stacker_core::Result<stacker_core::image::Rgb16> {
        self.log
            .lock()
            .unwrap()
            .push((self.inner.name().to_owned(), half_size));
        self.inner.decode(half_size)
    }
}

#[test]
fn start_aligns_toggled_on_and_blends_non_excluded() {
    let (mut s, _dir) = session_with_two_groups("sess_stack_blend");
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = log.clone();
    s.set_source_factory(Arc::new(move |path| {
        Arc::new(Recording {
            inner: FileSource::new(path),
            log: sink.clone(),
        })
    }));
    s.select_group(GroupId(1), true);
    s.open_wizard().unwrap();
    // Opening the wizard decodes nothing: there is no analysis before Start.
    std::thread::sleep(Duration::from_millis(300));
    assert!(log.lock().unwrap().is_empty(), "{:?}", log.lock().unwrap());
    let items = items_named(&s, "a_");
    let w = s.wizard_mut().unwrap();
    // Frames -> Method -> Back -> Method -> Start, one toggle changed.
    w.next().unwrap();
    w.back().unwrap();
    w.toggle(GroupId(1), items[0], false);
    w.next().unwrap();
    s.start_processing().unwrap();
    wait_batch_finished(&mut s);
    let batch = s.wizard().unwrap().batch().unwrap();
    assert!(
        matches!(batch.groups[0].state, GroupRunState::Done { .. }),
        "{:?}",
        batch.groups[0].state
    );
    // Only the toggled-on frames are decoded, all at full size: once for the
    // cache and once more when the depth-map blend needs the colour; none is
    // classified excluded, so all three are blended.
    let decodes: Vec<(String, bool)> = log.lock().unwrap().clone();
    assert!(decodes.iter().all(|(_, half)| !half));
    for name in ["a_01.tif", "a_02.tif", "a_03.tif"] {
        let n = decodes.iter().filter(|(d, _)| d == name).count();
        assert!((1..=2).contains(&n), "{name} decoded {n} times");
    }
    assert!(decodes.iter().all(|(d, _)| d != "a_00.tif"));
    let analysis = batch.groups[0].analysis.as_ref().expect("classified");
    assert_eq!(analysis.frames.len(), 3);
    assert!(
        analysis
            .frames
            .iter()
            .all(|f| f.class != stacker_core::outlier::classify::FrameClass::Excluded)
    );
}

#[test]
fn closing_before_processing_writes_nothing_and_keeps_groups() {
    let (mut s, dir) = session_with_two_groups("sess_stack_close");
    let before = group_snapshot(&s);
    for g in [GroupId(1), GroupId(2)] {
        s.select_group(g, true);
    }
    // Close on Frames, while the analysis may still run.
    s.open_wizard().unwrap();
    s.close_wizard().unwrap();
    assert!(s.wizard().is_none());
    // Close on Method.
    s.open_wizard().unwrap();
    s.wizard_mut().unwrap().next().unwrap();
    assert_eq!(s.wizard().unwrap().step(), Step::Method);
    s.close_wizard().unwrap();
    assert!(s.wizard().is_none());
    assert!(!dir.join("stacked").exists(), "nothing was written");
    assert_eq!(group_snapshot(&s), before);
    assert!(s.library().groups().iter().all(|g| !g.locked));
}

#[test]
fn groups_are_locked_while_queued_or_processing() {
    let (mut s, _dir) = session_with_two_groups("sess_stack_lock");
    start_both(&mut s);
    // Both groups are locked from the start; every edit of them is refused.
    for g in [GroupId(1), GroupId(2)] {
        assert!(s.library().group(g).unwrap().locked);
    }
    let a = items_named(&s, "a_");
    assert_eq!(
        s.edit(EditOp::RemoveFromGroup { items: vec![a[0]] }),
        Err(EditError::GroupLocked(GroupId(1)))
    );
    assert_eq!(
        s.edit(EditOp::DeleteGroup { group: GroupId(2) }),
        Err(EditError::GroupLocked(GroupId(2)))
    );
    assert_eq!(s.library().group(GroupId(1)).unwrap().members.len(), 4);
    // Each group unlocks when it is final; edits work again.
    wait_batch_finished(&mut s);
    for g in [GroupId(1), GroupId(2)] {
        assert!(!s.library().group(g).unwrap().locked);
    }
    s.edit(EditOp::RemoveFromGroup { items: vec![a[0]] })
        .unwrap();
    assert_eq!(s.library().group(GroupId(1)).unwrap().members.len(), 3);
}

#[test]
fn navigation_during_batch_asks_to_cancel() {
    let (mut s, dir) = session_with_two_groups("sess_stack_nav");
    let other = temp_dir("sess_stack_nav_other");
    std::fs::create_dir_all(other.join("sub")).unwrap();
    s.select_group(GroupId(1), true);
    s.open_wizard().unwrap();
    s.wizard_mut().unwrap().next().unwrap();
    s.start_processing().unwrap();
    let items_before = s.library().items().len();
    let groups_before = group_snapshot(&s);

    // Declining keeps the listing and the batch.
    assert_eq!(s.open_dir(&other), NavOutcome::ConfirmCancelBatch);
    assert_eq!(s.resolve_navigation(false), None);
    assert_eq!(s.current_dir(), Some(dir.as_path()));
    assert_eq!(s.library().items().len(), items_before);
    assert_eq!(group_snapshot(&s), groups_before);
    wait_batch_finished(&mut s);
    assert!(matches!(
        s.wizard().unwrap().batch().unwrap().groups[0].state,
        GroupRunState::Done { .. }
    ));
    assert!(dir.join("stacked").join("a_00_stack.tif").exists());
    s.close_wizard().unwrap();

    // Accepting cancels the batch and navigates. Starting the first batch
    // unchecked its group (U13), so it is checked again.
    s.select_group(GroupId(1), true);
    s.open_wizard().unwrap();
    s.wizard_mut().unwrap().next().unwrap();
    s.start_processing().unwrap();
    assert_eq!(s.open_dir(&other), NavOutcome::ConfirmCancelBatch);
    assert_eq!(s.resolve_navigation(true), Some(NavOutcome::Opened));
    assert_eq!(s.current_dir(), Some(other.as_path()));
    assert!(s.library().items().is_empty());
    assert!(s.library().groups().is_empty());
    assert!(s.wizard().is_none());
    // The cancelled batch writes nothing more.
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        common::stacked_outputs(&dir),
        vec!["a_00_stack.tif".to_string()]
    );
}

#[test]
fn two_selected_groups_produce_two_tiffs_end_to_end() {
    let (mut s, dir) = session_with_two_groups("sess_stack_e2e");
    start_both(&mut s);
    wait_batch_finished(&mut s);
    let batch = s.wizard().unwrap().batch().unwrap().clone();
    assert!(batch.finished());
    assert_eq!(
        common::stacked_outputs(&dir),
        vec!["a_00_stack.tif".to_string(), "b_00_stack.tif".to_string()]
    );
    for (run, truth) in batch.groups.iter().zip([&stacks().0, &stacks().1]) {
        let GroupRunState::Done { output } = &run.state else {
            panic!("group {:?} is {:?}", run.group, run.state);
        };
        let tags = read_tags(output).unwrap();
        assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
        assert_eq!(tags.samples_per_pixel, 3);
        // Identity-geometry frames: the crop loses at most a couple of pixels.
        assert!(
            (SIZE.width - 4..=SIZE.width).contains(&tags.width)
                && (SIZE.height - 4..=SIZE.height).contains(&tags.height),
            "{}x{}",
            tags.width,
            tags.height
        );
        let out = decode_raster(output).unwrap();
        let db = best_psnr_in(&truth_as_decoded(&truth.ground_truth, &dir), &out);
        assert!(db >= 35.0, "group {:?}: PSNR {db:.1} dB", run.group);
    }
    s.close_wizard().unwrap();
}

/// Name, size, modification time and content hash of every file directly in `dir`.
fn fingerprint(dir: &Path) -> Vec<(String, u64, std::time::SystemTime, u64)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_type().unwrap().is_file())
        .map(|e| {
            let meta = e.metadata().unwrap();
            let mut h = DefaultHasher::new();
            std::fs::read(e.path()).unwrap().hash(&mut h);
            (
                e.file_name().to_string_lossy().into_owned(),
                meta.len(),
                meta.modified().unwrap(),
                h.finish(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn source_files_are_never_modified() {
    let dir = temp_dir("sess_stack_untouched");
    write_group_files(&stacks().0, &dir, "a_", 1_000);
    let before = fingerprint(&dir);
    assert_eq!(before.len(), 4);

    let mut s = Session::new(Arc::new(|| {}));
    s.open_dir(&dir);
    pump_until(&mut s, "thumbnails", |s| {
        s.library()
            .items()
            .iter()
            .all(|i| !matches!(i.state, ItemState::Pending))
    });
    // Group automatically, then edit by hand.
    s.group_automatically();
    pump_until(&mut s, "grouping", |s| !s.grouping_running());
    let items = items_named(&s, "a_");
    if s.library().groups().is_empty() {
        s.edit(EditOp::CreateGroup {
            items: items.clone(),
        })
        .unwrap();
    }
    let group = s.library().groups()[0].id;
    s.edit(EditOp::RemoveFromGroup {
        items: vec![items[3]],
    })
    .unwrap();
    s.edit(EditOp::MoveToGroup {
        items: vec![items[3]],
        group,
    })
    .unwrap();
    // Stack to the end, then start again and cancel.
    s.select_group(group, true);
    s.open_wizard().unwrap();
    s.wizard_mut().unwrap().next().unwrap();
    s.start_processing().unwrap();
    wait_batch_finished(&mut s);
    s.close_wizard().unwrap();
    // The finished batch unchecked the group (U13); check it again.
    s.select_group(group, true);
    s.open_wizard().unwrap();
    s.wizard_mut().unwrap().next().unwrap();
    s.start_processing().unwrap();
    s.cancel_batch();
    wait_batch_finished(&mut s);
    s.close_wizard().unwrap();

    assert_eq!(fingerprint(&dir), before);
    assert!(dir.join("stacked").is_dir(), "output went to stacked/");
}

/// Six frames at the analysis scale with a region of frame 3 displaced
/// (OUT-01 AC 3), so processing leaves it out.
fn bad_frame_stack() -> SynthStack {
    let size = Size {
        width: 2000,
        height: 1333,
    };
    let centre = stacker_core::align::model::Transform::translation(1000.0, 666.5);
    let transforms = (0..6)
        .map(|k| {
            let f = k as f64 / 5.0;
            stacker_core::align::model::Transform::translation(30.0 * f, -24.0 * f)
                .compose(&centre)
                .compose(&stacker_core::align::model::Transform::similarity(
                    1.0 + 0.03 * f,
                    (0.6 * f).to_radians(),
                    0.0,
                    0.0,
                ))
                .compose(&centre.inverse())
        })
        .collect();
    let mut s = build_stack(&StackSpec {
        size,
        frames: 6,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms,
        seed: 5,
    });
    let moved = stacker_core::testkit::fabricate::displace_region(&s.frames[3].image, 0.10, 40, 0);
    s.frames[3].image = Arc::new(moved);
    s
}

#[test]
fn reinclude_refuses_group_reusing_alignment() {
    let dir = temp_dir("sess_stack_reinclude");
    write_group_files(&bad_frame_stack(), &dir, "a_", 1_000);
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut s = Session::new(Arc::new(|| {}));
    let sink = log.clone();
    s.set_source_factory(Arc::new(move |path| {
        Arc::new(Recording {
            inner: FileSource::new(path),
            log: sink.clone(),
        })
    }));
    s.open_dir(&dir);
    pump_until(&mut s, "thumbnails", |s| {
        s.library()
            .items()
            .iter()
            .all(|i| !matches!(i.state, ItemState::Pending))
    });
    let items = items_named(&s, "a_");
    s.edit(EditOp::CreateGroup {
        items: items.clone(),
    })
    .unwrap();
    s.select_group(GroupId(1), true);
    s.open_wizard().unwrap();
    s.wizard_mut().unwrap().next().unwrap();
    s.start_processing().unwrap();
    wait_batch_finished(&mut s);
    let GroupRunState::Done { output } =
        s.wizard().unwrap().batch().unwrap().groups[0].state.clone()
    else {
        panic!("{:?}", s.wizard().unwrap().batch().unwrap().groups[0].state);
    };
    // The displaced frame is the one outlier, and it was left out.
    let outliers: Vec<ItemId> = s
        .wizard()
        .unwrap()
        .outliers(GroupId(1))
        .iter()
        .filter(|f| f.class == Some(stacker_core::outlier::classify::FrameClass::Excluded))
        .map(|f| f.item)
        .collect();
    assert_eq!(outliers, vec![items[3]]);
    let first_names: Vec<String> = log.lock().unwrap().iter().map(|(n, _)| n.clone()).collect();
    // One decode per frame for the cache, and a second for each frame the
    // blend reaches (the depth-map blend decodes colour on demand).
    assert!(
        (6..=12).contains(&first_names.len()),
        "decodes: {first_names:?}"
    );
    let before = std::fs::read(&output).unwrap();
    log.lock().unwrap().clear();

    s.reinclude(GroupId(1), &[items[3]]).unwrap();
    s.refuse(GroupId(1)).unwrap();
    assert!(
        !s.wizard().unwrap().batch().unwrap().finished(),
        "the group shows as busy while it re-fuses"
    );
    wait_batch_finished(&mut s);
    let batch = s.wizard().unwrap().batch().unwrap();
    assert_eq!(
        batch.groups[0].state,
        GroupRunState::Done {
            output: output.clone()
        }
    );
    assert_ne!(
        std::fs::read(&output).unwrap(),
        before,
        "the TIFF is overwritten"
    );
    assert_eq!(
        common::stacked_outputs(&dir),
        vec!["a_00_stack.tif".to_string()]
    );
    // The re-fuse decodes the six frames for its cache, the re-included one
    // among them, and again those the blend reaches; nothing else: the group
    // is not aligned or analysed again.
    let again: Vec<(String, bool)> = log.lock().unwrap().clone();
    assert!(again.iter().all(|(_, half)| !half));
    for k in 0..6 {
        let name = format!("a_{k:02}.tif");
        let n = again.iter().filter(|(d, _)| *d == name).count();
        assert!((1..=2).contains(&n), "{name} decoded {n} times");
    }
    s.close_wizard().unwrap();
}
