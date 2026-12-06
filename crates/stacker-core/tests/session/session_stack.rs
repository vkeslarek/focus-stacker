//! The session's wizard and batch on synthetic TIFF stacks written to temp
//! directories (STK-01, WIZ-01, EDIT-01).

use stacker_core::io::metadata::FrameMetadata;
use stacker_core::io::raster::RasterDecoder;
use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::library::{EditError, EditOperation, GroupId, ItemId, ItemState};
use stacker_core::session::{NavigationOutcome, Session, SessionError};
use stacker_core::stack::batch::GroupRunState;
use stacker_core::testkit::synthetic::SyntheticStack;
use stacker_core::testkit::tiff_check::TiffTags;
use stacker_core::wizard::Step;
use stacker_core_fixtures::{FusionRun, SessionDriver, SyntheticBracket, TemporaryFolder};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The folder of two brackets opened in a session, and the checks the session tests share.
struct TwoGroupSession;

impl TwoGroupSession {
    /// A directory with the frames `a_00..a_03` and `b_00..b_03`, opened in a
    /// session with both brackets grouped by hand: Group 1 is `a_`, Group 2 `b_`.
    fn open(name: &str) -> (Session, PathBuf) {
        let directory = TemporaryFolder::create(name);
        TemporaryFolder::write_group_files(
            &SyntheticBracket::two_stacks().0,
            &directory,
            "a_",
            1_000,
        );
        TemporaryFolder::write_group_files(
            &SyntheticBracket::two_stacks().1,
            &directory,
            "b_",
            5_000,
        );
        let mut session = TwoGroupSession::new_session();
        assert_eq!(
            session.open_directory(&directory),
            NavigationOutcome::Opened
        );
        SessionDriver::pump_session_through_batch(
            &mut session,
            "thumbnails",
            TwoGroupSession::thumbnails_settled,
        );
        for prefix in ["a_", "b_"] {
            let items = TwoGroupSession::items_named(&session, prefix);
            session.edit(EditOperation::CreateGroup { items }).unwrap();
        }
        (session, directory)
    }

    /// The ids of the items whose file name starts with `prefix`.
    fn items_named(session: &Session, prefix: &str) -> Vec<ItemId> {
        session
            .library()
            .items()
            .iter()
            .filter(|item| item.file_name.starts_with(prefix))
            .map(|item| item.id)
            .collect()
    }

    /// Pumps `session` until its batch is finished.
    fn wait_batch_finished(session: &mut Session) {
        SessionDriver::pump_session_through_batch(session, "batch", |session| {
            session.wizard().unwrap().batch().unwrap().finished()
        });
    }

    /// Selects both groups, opens the wizard and goes through Frames and Method
    /// to the start.
    fn start_both(session: &mut Session) {
        for group_id in [GroupId(1), GroupId(2)] {
            session.select_group(group_id, true);
        }
        session.open_wizard().unwrap();
        let wizard = session.wizard_mutable().unwrap();
        wizard.advance().unwrap();
        session.start_processing().unwrap();
    }

    /// The id, name and members of every group of `session`.
    fn group_snapshot(session: &Session) -> Vec<(GroupId, String, Vec<ItemId>)> {
        session
            .library()
            .groups()
            .iter()
            .map(|group| (group.id, group.name.clone(), group.members.clone()))
            .collect()
    }

    /// Name, size, modification time and content hash of every file directly in `dir`.
    fn fingerprint(directory: &Path) -> Vec<(String, u64, std::time::SystemTime, u64)> {
        let mut entries: Vec<_> = std::fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.file_type().unwrap().is_file())
            .map(|entry| {
                let metadata = entry.metadata().unwrap();
                let mut hash = DefaultHasher::new();
                std::fs::read(entry.path()).unwrap().hash(&mut hash);
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    metadata.len(),
                    metadata.modified().unwrap(),
                    hash.finish(),
                )
            })
            .collect();
        entries.sort();
        entries
    }

    /// Selects `group`, opens the wizard, goes through Frames and Method and starts processing.
    fn start_one_group(session: &mut Session, group: GroupId) {
        session.select_group(group, true);
        session.open_wizard().unwrap();
        session.wizard_mutable().unwrap().advance().unwrap();
        session.start_processing().unwrap();
    }

    /// A session that has no listing and no wake-up callback.
    fn new_session() -> Session {
        Session::new(Arc::new(|| {}))
    }

    /// Whether every thumbnail of the listing has arrived, ready or failed.
    fn thumbnails_settled(session: &Session) -> bool {
        session
            .library()
            .items()
            .iter()
            .all(|item| !matches!(item.state, ItemState::Pending))
    }
}

/// Opening the wizard needs a selected group, covers only the selected groups with their frames, and refuses a second wizard.
#[test]
fn open_wizard_covers_selected_groups() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut session, _dir) = TwoGroupSession::open("sess_stack_open");
    // Nothing selected: refused.
    assert_eq!(session.open_wizard(), Err(SessionError::NoGroupSelected));
    assert!(session.wizard().is_none());
    // Only Group 2 selected.
    session.select_group(GroupId(2), true);
    session.open_wizard().unwrap();
    let wizard = session.wizard().unwrap();
    assert_eq!(wizard.step(), Step::Frames);
    assert_eq!(wizard.groups().len(), 1);
    assert_eq!(wizard.groups()[0].id, GroupId(2));
    assert_eq!(wizard.groups()[0].name, "Group 2");
    let items: Vec<ItemId> = wizard.groups()[0]
        .frames
        .iter()
        .map(|frame| frame.item)
        .collect();
    assert_eq!(items, TwoGroupSession::items_named(&session, "b_"));
    // A second wizard cannot open over the first.
    assert_eq!(session.open_wizard(), Err(SessionError::WizardOpen));
}

/// Records every decode a source performs.
struct Recording {
    inner: FileSource,
    log: Arc<Mutex<Vec<(String, bool)>>>,
}

impl Recording {
    /// Makes `session` read every file through a recording source, and returns the log of the
    /// decodes: the file name and whether it was a half-size decode.
    fn install(session: &mut Session) -> Arc<Mutex<Vec<(String, bool)>>> {
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = log.clone();
        session.set_source_factory(Arc::new(move |path| {
            Arc::new(Recording {
                inner: FileSource::new(path),
                log: sink.clone(),
            })
        }));
        log
    }
}

impl FrameSource for Recording {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn metadata(&self) -> stacker_core::Result<FrameMetadata> {
        self.inner.metadata()
    }

    fn decode(&self, half_size: bool) -> stacker_core::Result<stacker_core::image::Rgb16> {
        self.log
            .lock()
            .unwrap()
            .push((self.inner.name().to_owned(), half_size));
        self.inner.decode(half_size)
    }
}

/// Opening the wizard decodes nothing; after Start only the frames toggled on are decoded, at full size, and the frames not classified excluded are blended.
#[test]
fn start_aligns_toggled_on_and_blends_frames_not_excluded() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut session, _dir) = TwoGroupSession::open("sess_stack_blend");
    let log = Recording::install(&mut session);
    session.select_group(GroupId(1), true);
    session.open_wizard().unwrap();
    // Opening the wizard decodes nothing: there is no analysis before Start.
    std::thread::sleep(Duration::from_millis(300));
    assert!(log.lock().unwrap().is_empty(), "{:?}", log.lock().unwrap());
    let items = TwoGroupSession::items_named(&session, "a_");
    let wizard = session.wizard_mutable().unwrap();
    // Frames -> Method -> Back -> Method -> Start, one toggle changed.
    wizard.advance().unwrap();
    wizard.back().unwrap();
    wizard.toggle(GroupId(1), items[0], false);
    wizard.advance().unwrap();
    session.start_processing().unwrap();
    TwoGroupSession::wait_batch_finished(&mut session);
    let batch = session.wizard().unwrap().batch().unwrap();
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
        let count = decodes
            .iter()
            .filter(|(decoded_name, _)| decoded_name == name)
            .count();
        assert!((1..=2).contains(&count), "{name} decoded {count} times");
    }
    assert!(
        decodes
            .iter()
            .all(|(decoded_name, _)| decoded_name != "a_00.tif")
    );
    let analysis = batch.groups[0].analysis.as_ref().expect("classified");
    assert_eq!(analysis.frames.len(), 3);
    assert!(
        analysis
            .frames
            .iter()
            .all(|frame| frame.class != stacker_core::outlier::classify::FrameClass::Excluded)
    );
}

/// Closing the wizard on Frames or on Method writes nothing and leaves the groups and their locks as they were.
#[test]
fn closing_before_processing_writes_nothing_and_keeps_groups() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut session, directory) = TwoGroupSession::open("sess_stack_close");
    let before = TwoGroupSession::group_snapshot(&session);
    for group in [GroupId(1), GroupId(2)] {
        session.select_group(group, true);
    }
    // Close on Frames, while the analysis may still run.
    session.open_wizard().unwrap();
    session.close_wizard().unwrap();
    assert!(session.wizard().is_none());
    // Close on Method.
    session.open_wizard().unwrap();
    session.wizard_mutable().unwrap().advance().unwrap();
    assert_eq!(session.wizard().unwrap().step(), Step::Method);
    session.close_wizard().unwrap();
    assert!(session.wizard().is_none());
    assert!(!directory.join("stacked").exists(), "nothing was written");
    assert_eq!(TwoGroupSession::group_snapshot(&session), before);
    assert!(session.library().groups().iter().all(|group| !group.locked));
}

/// Groups are locked from Start, every edit of them is refused, and each unlocks when its batch run is final.
#[test]
fn groups_are_locked_while_queued_or_processing() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut session, _dir) = TwoGroupSession::open("sess_stack_lock");
    TwoGroupSession::start_both(&mut session);
    // Both groups are locked from the start; every edit of them is refused.
    for group in [GroupId(1), GroupId(2)] {
        assert!(session.library().group(group).unwrap().locked);
    }
    let first_items = TwoGroupSession::items_named(&session, "a_");
    assert_eq!(
        session.edit(EditOperation::RemoveFromGroup {
            items: vec![first_items[0]]
        }),
        Err(EditError::GroupLocked(GroupId(1)))
    );
    assert_eq!(
        session.edit(EditOperation::DeleteGroup { group: GroupId(2) }),
        Err(EditError::GroupLocked(GroupId(2)))
    );
    assert_eq!(
        session.library().group(GroupId(1)).unwrap().members.len(),
        4
    );
    // Each group unlocks when it is final; edits work again.
    TwoGroupSession::wait_batch_finished(&mut session);
    for group in [GroupId(1), GroupId(2)] {
        assert!(!session.library().group(group).unwrap().locked);
    }
    session
        .edit(EditOperation::RemoveFromGroup {
            items: vec![first_items[0]],
        })
        .unwrap();
    assert_eq!(
        session.library().group(GroupId(1)).unwrap().members.len(),
        3
    );
}

/// Opening another folder during a batch asks to cancel it: declining keeps the listing and the batch, accepting cancels the batch, navigates and writes nothing more.
#[test]
fn navigation_during_batch_asks_to_cancel() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut session, directory) = TwoGroupSession::open("sess_stack_nav");
    let other = TemporaryFolder::create("sess_stack_nav_other");
    std::fs::create_dir_all(other.join("sub")).unwrap();
    TwoGroupSession::start_one_group(&mut session, GroupId(1));
    let items_before = session.library().items().len();
    let groups_before = TwoGroupSession::group_snapshot(&session);

    // Declining keeps the listing and the batch.
    assert_eq!(
        session.open_directory(&other),
        NavigationOutcome::ConfirmCancelBatch
    );
    assert_eq!(session.resolve_navigation(false), None);
    assert_eq!(session.current_directory(), Some(directory.as_path()));
    assert_eq!(session.library().items().len(), items_before);
    assert_eq!(TwoGroupSession::group_snapshot(&session), groups_before);
    TwoGroupSession::wait_batch_finished(&mut session);
    assert!(matches!(
        session.wizard().unwrap().batch().unwrap().groups[0].state,
        GroupRunState::Done { .. }
    ));
    assert!(directory.join("stacked").join("a_00_stack.tif").exists());
    session.close_wizard().unwrap();

    // Accepting cancels the batch and navigates. Starting the first batch
    // unchecked its group (U13), so it is checked again.
    TwoGroupSession::start_one_group(&mut session, GroupId(1));
    assert_eq!(
        session.open_directory(&other),
        NavigationOutcome::ConfirmCancelBatch
    );
    assert_eq!(
        session.resolve_navigation(true),
        Some(NavigationOutcome::Opened)
    );
    assert_eq!(session.current_directory(), Some(other.as_path()));
    assert!(session.library().items().is_empty());
    assert!(session.library().groups().is_empty());
    assert!(session.wizard().is_none());
    // The cancelled batch writes nothing more.
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        TemporaryFolder::stacked_outputs(&directory),
        vec!["a_00_stack.tif".to_string()]
    );
}

/// Two selected groups produce two 16-bit TIFFs of about the frame size, each matching its ground truth with a PSNR of at least 35 dB.
#[test]
fn two_selected_groups_produce_two_tiffs_end_to_end() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut session, directory) = TwoGroupSession::open("sess_stack_e2e");
    TwoGroupSession::start_both(&mut session);
    TwoGroupSession::wait_batch_finished(&mut session);
    let batch = session.wizard().unwrap().batch().unwrap().clone();
    assert!(batch.finished());
    assert_eq!(
        TemporaryFolder::stacked_outputs(&directory),
        vec!["a_00_stack.tif".to_string(), "b_00_stack.tif".to_string()]
    );
    for (run, truth) in batch.groups.iter().zip([
        &SyntheticBracket::two_stacks().0,
        &SyntheticBracket::two_stacks().1,
    ]) {
        let GroupRunState::Done { output } = &run.state else {
            panic!("group {:?} is {:?}", run.group, run.state);
        };
        let tags = TiffTags::read(output).unwrap();
        assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
        assert_eq!(tags.samples_per_pixel, 3);
        // Identity-geometry frames: the crop loses at most a couple of pixels.
        assert!(
            (SyntheticBracket::GROUP_SIZE.width - 4..=SyntheticBracket::GROUP_SIZE.width)
                .contains(&tags.width)
                && (SyntheticBracket::GROUP_SIZE.height - 4..=SyntheticBracket::GROUP_SIZE.height)
                    .contains(&tags.height),
            "{}x{}",
            tags.width,
            tags.height
        );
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
    session.close_wizard().unwrap();
}

/// Grouping, editing, stacking and cancelling never change a source file: name, size, modification time and content stay the same, and the output goes to `stacked/`.
#[test]
fn source_files_are_never_modified() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("sess_stack_untouched");
    TemporaryFolder::write_group_files(&SyntheticBracket::two_stacks().0, &directory, "a_", 1_000);
    let before = TwoGroupSession::fingerprint(&directory);
    assert_eq!(before.len(), 4);

    let mut session = TwoGroupSession::new_session();
    session.open_directory(&directory);
    SessionDriver::pump_session_through_batch(
        &mut session,
        "thumbnails",
        TwoGroupSession::thumbnails_settled,
    );
    // Group automatically, then edit by hand.
    session.group_automatically();
    SessionDriver::pump_session_through_batch(&mut session, "grouping", |session| {
        !session.grouping_running()
    });
    let items = TwoGroupSession::items_named(&session, "a_");
    if session.library().groups().is_empty() {
        session
            .edit(EditOperation::CreateGroup {
                items: items.clone(),
            })
            .unwrap();
    }
    let group = session.library().groups()[0].id;
    session
        .edit(EditOperation::RemoveFromGroup {
            items: vec![items[3]],
        })
        .unwrap();
    session
        .edit(EditOperation::MoveToGroup {
            items: vec![items[3]],
            group,
        })
        .unwrap();
    // Stack to the end, then start again and cancel.
    TwoGroupSession::start_one_group(&mut session, group);
    TwoGroupSession::wait_batch_finished(&mut session);
    session.close_wizard().unwrap();
    // The finished batch unchecked the group (U13); check it again.
    TwoGroupSession::start_one_group(&mut session, group);
    session.cancel_batch();
    TwoGroupSession::wait_batch_finished(&mut session);
    session.close_wizard().unwrap();

    assert_eq!(TwoGroupSession::fingerprint(&directory), before);
    assert!(
        directory.join("stacked").is_dir(),
        "output went to stacked/"
    );
}

/// Re-including the excluded frame and fusing again overwrites the output, decodes the frames again for its cache and aligns or analyses nothing again.
#[test]
fn reinclude_refuses_group_reusing_alignment() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("sess_stack_reinclude");
    TemporaryFolder::write_group_files(
        &SyntheticStack::drifting_with_foreign_frame(),
        &directory,
        "a_",
        1_000,
    );
    let mut session = TwoGroupSession::new_session();
    let log = Recording::install(&mut session);
    session.open_directory(&directory);
    SessionDriver::pump_session_through_batch(
        &mut session,
        "thumbnails",
        TwoGroupSession::thumbnails_settled,
    );
    let items = TwoGroupSession::items_named(&session, "a_");
    session
        .edit(EditOperation::CreateGroup {
            items: items.clone(),
        })
        .unwrap();
    TwoGroupSession::start_one_group(&mut session, GroupId(1));
    TwoGroupSession::wait_batch_finished(&mut session);
    let GroupRunState::Done { output } = session.wizard().unwrap().batch().unwrap().groups[0]
        .state
        .clone()
    else {
        panic!(
            "{:?}",
            session.wizard().unwrap().batch().unwrap().groups[0].state
        );
    };
    // The foreign frame is the one outlier, and it was left out.
    let outliers: Vec<ItemId> = session
        .wizard()
        .unwrap()
        .outliers(GroupId(1))
        .iter()
        .filter(|frame| frame.class == Some(stacker_core::outlier::classify::FrameClass::Excluded))
        .map(|frame| frame.item)
        .collect();
    assert_eq!(outliers, vec![items[3]]);
    let first_names: Vec<String> = log
        .lock()
        .unwrap()
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    // One decode per frame for the cache, and a second for each frame the
    // blend reaches (the depth-map blend decodes colour on demand).
    assert!(
        (6..=12).contains(&first_names.len()),
        "decodes: {first_names:?}"
    );
    let before = std::fs::read(&output).unwrap();
    log.lock().unwrap().clear();

    session.reinclude(GroupId(1), &[items[3]]).unwrap();
    session.refuse(GroupId(1)).unwrap();
    assert!(
        !session.wizard().unwrap().batch().unwrap().finished(),
        "the group shows as busy while it re-fuses"
    );
    TwoGroupSession::wait_batch_finished(&mut session);
    let batch = session.wizard().unwrap().batch().unwrap();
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
        TemporaryFolder::stacked_outputs(&directory),
        vec!["a_00_stack.tif".to_string()]
    );
    // The re-fuse decodes the six frames for its cache, the re-included one
    // among them, and again those the blend reaches; nothing else: the group
    // is not aligned or analysed again.
    let again: Vec<(String, bool)> = log.lock().unwrap().clone();
    assert!(again.iter().all(|(_, half)| !half));
    for frame_index in 0..6 {
        let name = format!("a_{frame_index:02}.tif");
        let count = again
            .iter()
            .filter(|(decoded_name, _)| *decoded_name == name)
            .count();
        assert!((1..=2).contains(&count), "{name} decoded {count} times");
    }
    session.close_wizard().unwrap();
}
