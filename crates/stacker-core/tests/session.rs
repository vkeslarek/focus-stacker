//! Session tests: browsing, thumbnails and grouping on temp directories of
//! small synthetic image files.

use stacker_core::image::{Rgb16, Size};
use stacker_core::library::{EditOp, ItemId, ItemState, SelectMode};
use stacker_core::session::{GroupOutcome, NavOutcome, Session};
use stacker_core::testkit::files;
use stacker_core::testkit::scene::{Scene, render};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn scene_frame(seed: u64) -> Rgb16 {
    let t = stacker_core::align::model::Transform::identity();
    render(
        &Scene::new(seed),
        Size {
            width: 96,
            height: 64,
        },
        &t,
    )
}

/// `n` identical frames one second apart: they form one group.
fn bracket(dir: &Path, prefix: &str, n: usize, base_time: i64) -> Vec<PathBuf> {
    (0..n)
        .map(|i| {
            let path = dir.join(format!("{prefix}{i}.png"));
            files::write_image(&path, &scene_frame(7)).unwrap();
            files::set_mtime(&path, base_time + i as i64).unwrap();
            path
        })
        .collect()
}

fn session() -> Session {
    Session::new(Arc::new(|| {}))
}

/// Pumps until `done` holds; fails after 60 s.
fn pump_until(s: &mut Session, what: &str, mut done: impl FnMut(&Session) -> bool) {
    let start = Instant::now();
    while !done(s) {
        assert!(start.elapsed() < Duration::from_secs(60), "timeout: {what}");
        s.pump();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn all_thumbs_settled(s: &Session) -> bool {
    s.library()
        .items()
        .iter()
        .all(|i| !matches!(i.state, ItemState::Pending))
}

fn group_names(s: &Session) -> Vec<Vec<String>> {
    s.library()
        .groups()
        .iter()
        .map(|g| {
            g.members
                .iter()
                .map(|&id| s.library().item(id).unwrap().file_name.clone())
                .collect()
        })
        .collect()
}

#[test]
fn thumbnails_arrive_for_every_listed_item() {
    let dir = temp_dir("sess_thumbs");
    bracket(&dir, "f", 4, 1_000_000);
    let mut s = session();
    assert_eq!(s.open_dir(&dir), NavOutcome::Opened);
    pump_until(&mut s, "thumbnails", all_thumbs_settled);

    let items = s.library().items();
    assert_eq!(items.len(), 4);
    for (i, item) in items.iter().enumerate() {
        assert_eq!(item.file_name, format!("f{i}.png"));
        match &item.state {
            ItemState::Ready(t) => assert_eq!((t.width, t.height), (96, 64)),
            other => panic!("{} is {other:?}, expected Ready", item.file_name),
        }
    }
}

#[test]
fn thumbnails_pending_until_worker_delivers() {
    let dir = temp_dir("sess_pending");
    bracket(&dir, "f", 3, 1_000_000);
    let mut s = session();
    s.open_dir(&dir);
    // Nothing changes state before pump: every item is Pending.
    assert!(
        s.library()
            .items()
            .iter()
            .all(|i| matches!(i.state, ItemState::Pending))
    );
    // Selection and edits work with the thumbnails still pending.
    s.select_item(ItemId(1), SelectMode::Single);
    assert_eq!(s.library().selected_items(), [ItemId(1)]);
    s.edit(EditOp::CreateGroup {
        items: vec![ItemId(0), ItemId(1)],
    })
    .unwrap();
    assert_eq!(s.library().groups().len(), 1);

    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    assert!(
        s.library()
            .items()
            .iter()
            .all(|i| matches!(i.state, ItemState::Ready(_)))
    );
    // The edit and the selection survived the arrival of the thumbnails.
    assert_eq!(s.library().groups()[0].members, [ItemId(0), ItemId(1)]);
    assert_eq!(s.library().selected_items(), [ItemId(1)]);
}

#[test]
fn undecodable_file_keeps_error_and_is_never_grouped() {
    let dir = temp_dir("sess_corrupt");
    bracket(&dir, "f", 3, 1_000_000);
    let bad = dir.join("broken.cr3");
    files::corrupt_file(&bad).unwrap();
    files::set_mtime(&bad, 1_000_001).unwrap(); // sorts inside the bracket
    let mut s = session();
    s.open_dir(&dir);
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    assert_eq!(s.group_automatically(), GroupOutcome::Started);
    pump_until(&mut s, "grouping", |s| !s.grouping_running());

    let broken = s
        .library()
        .items()
        .iter()
        .find(|i| i.file_name == "broken.cr3")
        .expect("the corrupt file stays listed");
    match &broken.state {
        ItemState::Error(msg) => assert!(!msg.is_empty()),
        other => panic!("expected Error, got {other:?}"),
    }
    assert_eq!(broken.group, None);
    assert!(
        s.library()
            .groups()
            .iter()
            .all(|g| !g.members.contains(&broken.id))
    );
    // The decodable frames are grouped.
    assert_eq!(group_names(&s), [["f0.png", "f1.png", "f2.png"]]);
}

#[test]
fn navigation_replaces_listing_and_discards_groups() {
    let dir = temp_dir("sess_nav");
    bracket(&dir, "top", 3, 1_000_000);
    let sub = dir.join("sub");
    std::fs::create_dir(&sub).unwrap();
    bracket(&sub, "deep", 2, 2_000_000);

    let mut s = session();
    s.open_dir(&dir);
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    s.group_automatically();
    pump_until(&mut s, "grouping", |s| !s.grouping_running());
    assert_eq!(s.library().groups().len(), 1);
    assert_eq!(s.library().subdirs(), ["sub"]);

    // Into the subdirectory: its images only, no groups.
    assert_eq!(s.open_dir(&sub), NavOutcome::Opened);
    assert_eq!(s.current_dir(), Some(sub.as_path()));
    let names: Vec<_> = s
        .library()
        .items()
        .iter()
        .map(|i| i.file_name.clone())
        .collect();
    assert_eq!(names, ["deep0.png", "deep1.png"]);
    assert!(s.library().groups().is_empty());
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    assert!(s.library().groups().is_empty());

    // Back to the parent: its images again, no groups.
    s.open_dir(&dir);
    let names: Vec<_> = s
        .library()
        .items()
        .iter()
        .map(|i| i.file_name.clone())
        .collect();
    assert_eq!(names, ["top0.png", "top1.png", "top2.png"]);
    assert!(s.library().groups().is_empty());
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    assert!(s.library().groups().is_empty());

    // A directory that cannot be read leaves the listing alone.
    let outcome = s.open_dir(&dir.join("missing"));
    assert!(matches!(outcome, NavOutcome::Failed(m) if !m.is_empty()));
    assert_eq!(s.library().items().len(), 3);
}

#[test]
fn regroup_after_manual_edit_requires_confirmation() {
    let dir = temp_dir("sess_regroup");
    bracket(&dir, "f", 4, 1_000_000);
    let mut s = session();
    s.open_dir(&dir);
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    assert_eq!(s.group_automatically(), GroupOutcome::Started);
    pump_until(&mut s, "grouping", |s| !s.grouping_running());
    let automatic = group_names(&s);
    assert_eq!(automatic, [["f0.png", "f1.png", "f2.png", "f3.png"]]);

    // A manual edit: the last frame leaves the group.
    s.edit(EditOp::RemoveFromGroup {
        items: vec![ItemId(3)],
    })
    .unwrap();
    let edited = group_names(&s);
    assert_ne!(edited, automatic);

    assert_eq!(s.group_automatically(), GroupOutcome::NeedsConfirmation);
    // Nothing changes while the confirmation is pending, however long we wait.
    for _ in 0..20 {
        s.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(group_names(&s), edited);
    assert!(!s.grouping_running());

    s.confirm_regroup();
    pump_until(&mut s, "regrouping", |s| !s.grouping_running());
    assert_eq!(group_names(&s), automatic);
    assert!(!s.library().manually_edited());
}

#[test]
fn grouping_reports_progress_and_session_stays_usable() {
    let dir = temp_dir("sess_progress");
    bracket(&dir, "f", 10, 1_000_000);
    let mut s = session();
    s.open_dir(&dir);
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    assert_eq!(s.grouping_progress(), None);

    s.group_automatically();
    assert_eq!(s.grouping_progress(), Some(0.0));
    assert!(s.grouping_running());
    // Commands issued mid-run take effect at once.
    s.select_item(ItemId(2), SelectMode::Single);
    assert_eq!(s.library().selected_items(), [ItemId(2)]);

    let mut seen = vec![0.0f32];
    pump_until(&mut s, "grouping", |s| {
        seen.push(s.grouping_progress().unwrap());
        !s.grouping_running()
    });
    assert!(
        seen.windows(2).all(|w| w[0] <= w[1]),
        "not rising: {seen:?}"
    );
    assert_eq!(*seen.last().unwrap(), 1.0);
    assert_eq!(s.grouping_progress(), Some(1.0));
    // The selection made mid-run is still there after the groups arrived.
    assert_eq!(s.library().selected_items(), [ItemId(2)]);
    assert_eq!(s.library().groups().len(), 1);
}

#[test]
fn stop_grouping_keeps_groups() {
    let dir = temp_dir("sess_stop_grouping");
    bracket(&dir, "f", 4, 1_000_000);
    let mut s = session();
    s.open_dir(&dir);
    // A hand-made group that automatic grouping would replace.
    s.edit(EditOp::CreateGroup {
        items: vec![ItemId(0), ItemId(1)],
    })
    .unwrap();
    let manual = group_names(&s);
    assert_eq!(manual, [["f0.png", "f1.png"]]);

    // Stopped while it waits for the thumbnails.
    s.confirm_regroup();
    assert!(s.grouping_running());
    s.stop_grouping();
    assert!(!s.grouping_running());
    pump_until(&mut s, "thumbnails", all_thumbs_settled);
    std::thread::sleep(Duration::from_millis(300));
    s.pump();
    assert!(
        !s.grouping_running(),
        "stopping before the start means it never starts"
    );
    assert_eq!(group_names(&s), manual);

    // Stopped right after the worker started: whatever it computes is dropped.
    s.confirm_regroup();
    assert!(s.grouping_running());
    s.stop_grouping();
    assert!(!s.grouping_running());
    assert_eq!(s.grouping_progress(), None);
    std::thread::sleep(Duration::from_millis(300));
    s.pump();
    assert!(!s.grouping_running());
    assert_eq!(group_names(&s), manual, "the groups stay as they were");

    // Grouping works again afterwards.
    s.confirm_regroup();
    pump_until(&mut s, "grouping", |s| !s.grouping_running());
    assert_eq!(group_names(&s), [["f0.png", "f1.png", "f2.png", "f3.png"]]);
}
