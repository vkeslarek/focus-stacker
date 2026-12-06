//! Session tests: browsing, thumbnails and grouping on temp directories of
//! small synthetic image files.

use stacker_core::library::{EditOperation, ItemId, ItemState, SelectMode};
use stacker_core::session::{GroupOutcome, NavigationOutcome, Session};
use stacker_core::testkit::files::TestFiles;
use stacker_core_fixtures::{SessionDriver, SyntheticBracket, TemporaryFolder};
use std::sync::Arc;
use std::time::Duration;

/// The sessions the tests open and what they read from them.
struct SessionProbe;

impl SessionProbe {
    /// A session that has no wake-up callback.
    fn new_session() -> Session {
        Session::new(Arc::new(|| {}))
    }

    /// Whether every thumbnail of the listing has arrived, ready or failed.
    fn all_thumbnails_settled(session: &Session) -> bool {
        session
            .library()
            .items()
            .iter()
            .all(|item| !matches!(item.state, ItemState::Pending))
    }

    /// The file names of each group of the library, in group order.
    fn group_names(session: &Session) -> Vec<Vec<String>> {
        session
            .library()
            .groups()
            .iter()
            .map(|group| {
                group
                    .members
                    .iter()
                    .map(|&id| session.library().item(id).unwrap().file_name.clone())
                    .collect()
            })
            .collect()
    }
}

/// Opening a folder delivers a ready thumbnail of the expected size for every listed item.
#[test]
fn thumbnails_arrive_for_every_listed_item() {
    let directory = TemporaryFolder::create("sess_thumbs");
    SyntheticBracket::write_identical_frames(&directory, "f", 4, 1_000_000);
    let mut session = SessionProbe::new_session();
    assert_eq!(
        session.open_directory(&directory),
        NavigationOutcome::Opened
    );
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );

    let items = session.library().items();
    assert_eq!(items.len(), 4);
    for (index, item) in items.iter().enumerate() {
        assert_eq!(item.file_name, format!("f{index}.png"));
        match &item.state {
            ItemState::Ready(thumbnail) => {
                assert_eq!((thumbnail.width, thumbnail.height), (96, 64))
            }
            other => panic!("{} is {other:?}, expected Ready", item.file_name),
        }
    }
}

/// Items stay pending until the worker delivers, selection and edits work meanwhile, and both survive the arrival of the thumbnails.
#[test]
fn thumbnails_pending_until_worker_delivers() {
    let directory = TemporaryFolder::create("sess_pending");
    SyntheticBracket::write_identical_frames(&directory, "f", 3, 1_000_000);
    let mut session = SessionProbe::new_session();
    session.open_directory(&directory);
    // Nothing changes state before pump: every item is Pending.
    assert!(
        session
            .library()
            .items()
            .iter()
            .all(|item| matches!(item.state, ItemState::Pending))
    );
    // Selection and edits work with the thumbnails still pending.
    session.select_item(ItemId(1), SelectMode::Single);
    assert_eq!(session.library().selected_items(), [ItemId(1)]);
    session
        .edit(EditOperation::CreateGroup {
            items: vec![ItemId(0), ItemId(1)],
        })
        .unwrap();
    assert_eq!(session.library().groups().len(), 1);

    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    assert!(
        session
            .library()
            .items()
            .iter()
            .all(|item| matches!(item.state, ItemState::Ready(_)))
    );
    // The edit and the selection survived the arrival of the thumbnails.
    assert_eq!(
        session.library().groups()[0].members,
        [ItemId(0), ItemId(1)]
    );
    assert_eq!(session.library().selected_items(), [ItemId(1)]);
}

/// An undecodable file keeps the error state with the decoder message, is never put in a group, and the decodable frames around it are grouped.
#[test]
fn undecodable_file_keeps_error_and_is_never_grouped() {
    let directory = TemporaryFolder::create("sess_corrupt");
    SyntheticBracket::write_identical_frames(&directory, "f", 3, 1_000_000);
    let bad = directory.join("broken.cr3");
    TestFiles::corrupt_file(&bad).unwrap();
    TestFiles::set_modified_time(&bad, 1_000_001).unwrap(); // sorts inside the bracket
    let mut session = SessionProbe::new_session();
    session.open_directory(&directory);
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    assert_eq!(session.group_automatically(), GroupOutcome::Started);
    SessionDriver::pump_session_until(&mut session, "grouping", |session| {
        !session.grouping_running()
    });

    let broken = session
        .library()
        .items()
        .iter()
        .find(|item| item.file_name == "broken.cr3")
        .expect("the corrupt file stays listed");
    match &broken.state {
        ItemState::Error(message) => assert!(!message.is_empty()),
        other => panic!("expected Error, got {other:?}"),
    }
    assert_eq!(broken.group, None);
    assert!(
        session
            .library()
            .groups()
            .iter()
            .all(|group| !group.members.contains(&broken.id))
    );
    // The decodable frames are grouped.
    assert_eq!(
        SessionProbe::group_names(&session),
        [["f0.png", "f1.png", "f2.png"]]
    );
}

/// Opening another folder replaces the listing and discards the groups, the parent folder lists its own images again, and an unreadable folder leaves the listing alone.
#[test]
fn navigation_replaces_listing_and_discards_groups() {
    let directory = TemporaryFolder::create("sess_nav");
    SyntheticBracket::write_identical_frames(&directory, "top", 3, 1_000_000);
    let nested_directory = directory.join("sub");
    std::fs::create_dir(&nested_directory).unwrap();
    SyntheticBracket::write_identical_frames(&nested_directory, "deep", 2, 2_000_000);

    let mut session = SessionProbe::new_session();
    session.open_directory(&directory);
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    session.group_automatically();
    SessionDriver::pump_session_until(&mut session, "grouping", |session| {
        !session.grouping_running()
    });
    assert_eq!(session.library().groups().len(), 1);
    assert_eq!(session.library().subdirectories(), ["sub"]);

    // Into the subdirectory: its images only, no groups.
    assert_eq!(
        session.open_directory(&nested_directory),
        NavigationOutcome::Opened
    );
    assert_eq!(
        session.current_directory(),
        Some(nested_directory.as_path())
    );
    let names: Vec<_> = session
        .library()
        .items()
        .iter()
        .map(|item| item.file_name.clone())
        .collect();
    assert_eq!(names, ["deep0.png", "deep1.png"]);
    assert!(session.library().groups().is_empty());
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    assert!(session.library().groups().is_empty());

    // Back to the parent: its images again, no groups.
    session.open_directory(&directory);
    let names: Vec<_> = session
        .library()
        .items()
        .iter()
        .map(|item| item.file_name.clone())
        .collect();
    assert_eq!(names, ["top0.png", "top1.png", "top2.png"]);
    assert!(session.library().groups().is_empty());
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    assert!(session.library().groups().is_empty());

    // A directory that cannot be read leaves the listing alone.
    let outcome = session.open_directory(&directory.join("missing"));
    assert!(matches!(outcome, NavigationOutcome::Failed(m) if !m.is_empty()));
    assert_eq!(session.library().items().len(), 3);
}

/// Automatic grouping after a manual edit waits for confirmation and changes nothing meanwhile; once confirmed it restores the automatic groups and clears the edited flag.
#[test]
fn regroup_after_manual_edit_requires_confirmation() {
    let directory = TemporaryFolder::create("sess_regroup");
    SyntheticBracket::write_identical_frames(&directory, "f", 4, 1_000_000);
    let mut session = SessionProbe::new_session();
    session.open_directory(&directory);
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    assert_eq!(session.group_automatically(), GroupOutcome::Started);
    SessionDriver::pump_session_until(&mut session, "grouping", |session| {
        !session.grouping_running()
    });
    let automatic = SessionProbe::group_names(&session);
    assert_eq!(automatic, [["f0.png", "f1.png", "f2.png", "f3.png"]]);

    // A manual edit: the last frame leaves the group.
    session
        .edit(EditOperation::RemoveFromGroup {
            items: vec![ItemId(3)],
        })
        .unwrap();
    let edited = SessionProbe::group_names(&session);
    assert_ne!(edited, automatic);

    assert_eq!(
        session.group_automatically(),
        GroupOutcome::NeedsConfirmation
    );
    // Nothing changes while the confirmation is pending, however long we wait.
    for _ in 0..20 {
        session.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(SessionProbe::group_names(&session), edited);
    assert!(!session.grouping_running());

    session.confirm_regroup();
    SessionDriver::pump_session_until(&mut session, "regrouping", |session| {
        !session.grouping_running()
    });
    assert_eq!(SessionProbe::group_names(&session), automatic);
    assert!(!session.library().manually_edited());
}

/// Grouping reports progress that never falls and ends at 1, and commands issued while it runs take effect at once and survive its result.
#[test]
fn grouping_reports_progress_and_session_stays_usable() {
    let directory = TemporaryFolder::create("sess_progress");
    SyntheticBracket::write_identical_frames(&directory, "f", 10, 1_000_000);
    let mut session = SessionProbe::new_session();
    session.open_directory(&directory);
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    assert_eq!(session.grouping_progress(), None);

    session.group_automatically();
    assert_eq!(session.grouping_progress(), Some(0.0));
    assert!(session.grouping_running());
    // Commands issued mid-run take effect at once.
    session.select_item(ItemId(2), SelectMode::Single);
    assert_eq!(session.library().selected_items(), [ItemId(2)]);

    let mut seen = vec![0.0f32];
    SessionDriver::pump_session_until(&mut session, "grouping", |session| {
        seen.push(session.grouping_progress().unwrap());
        !session.grouping_running()
    });
    assert!(
        seen.windows(2).all(|pair| pair[0] <= pair[1]),
        "not rising: {seen:?}"
    );
    assert_eq!(*seen.last().unwrap(), 1.0);
    assert_eq!(session.grouping_progress(), Some(1.0));
    // The selection made mid-run is still there after the groups arrived.
    assert_eq!(session.library().selected_items(), [ItemId(2)]);
    assert_eq!(session.library().groups().len(), 1);
}

/// Stopping grouping, before the worker starts or right after, keeps the groups as they were and drops what the worker computes; grouping works again afterwards.
#[test]
fn stop_grouping_keeps_groups() {
    let directory = TemporaryFolder::create("sess_stop_grouping");
    SyntheticBracket::write_identical_frames(&directory, "f", 4, 1_000_000);
    let mut session = SessionProbe::new_session();
    session.open_directory(&directory);
    // A hand-made group that automatic grouping would replace.
    session
        .edit(EditOperation::CreateGroup {
            items: vec![ItemId(0), ItemId(1)],
        })
        .unwrap();
    let manual = SessionProbe::group_names(&session);
    assert_eq!(manual, [["f0.png", "f1.png"]]);

    // Stopped while it waits for the thumbnails.
    session.confirm_regroup();
    assert!(session.grouping_running());
    session.stop_grouping();
    assert!(!session.grouping_running());
    SessionDriver::pump_session_until(
        &mut session,
        "thumbnails",
        SessionProbe::all_thumbnails_settled,
    );
    std::thread::sleep(Duration::from_millis(300));
    session.pump();
    assert!(
        !session.grouping_running(),
        "stopping before the start means it never starts"
    );
    assert_eq!(SessionProbe::group_names(&session), manual);

    // Stopped right after the worker started: whatever it computes is dropped.
    session.confirm_regroup();
    assert!(session.grouping_running());
    session.stop_grouping();
    assert!(!session.grouping_running());
    assert_eq!(session.grouping_progress(), None);
    std::thread::sleep(Duration::from_millis(300));
    session.pump();
    assert!(!session.grouping_running());
    assert_eq!(
        SessionProbe::group_names(&session),
        manual,
        "the groups stay as they were"
    );

    // Grouping works again afterwards.
    session.confirm_regroup();
    SessionDriver::pump_session_until(&mut session, "grouping", |session| {
        !session.grouping_running()
    });
    assert_eq!(
        SessionProbe::group_names(&session),
        [["f0.png", "f1.png", "f2.png", "f3.png"]]
    );
}
