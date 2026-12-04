//! Unit tests of the facade: they may look at the session behind it.

use super::*;
use crate::align::model::Transform;
use crate::image::Size;
use crate::library::ItemState;
use crate::testkit::files;
use crate::testkit::scene::{Scene, render};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub(super) fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `n` identical frames one second apart.
pub(super) fn bracket(dir: &Path, n: usize) {
    let img = render(
        &Scene::new(7),
        Size {
            width: 96,
            height: 64,
        },
        &Transform::identity(),
    );
    for i in 0..n {
        let path = dir.join(format!("f{i}.png"));
        files::write_image(&path, &img).unwrap();
        files::set_mtime(&path, 1_000_000 + i as i64).unwrap();
    }
}

fn counting_waker() -> (Waker, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    (
        Arc::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
        }),
        calls,
    )
}

#[test]
fn worker_event_wakes_and_pump_applies() {
    let dir = temp_dir("api_wake");
    bracket(&dir, 3);
    let (waker, calls) = counting_waker();
    let mut stacker = Stacker::new(waker);
    stacker.execute(Command::OpenFolder(dir)).unwrap();
    let start = Instant::now();
    while calls.load(Ordering::SeqCst) == 0 {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "waker never called"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let before = stacker.revision();
    assert!(stacker.pump(), "pump must report the applied event");
    assert!(stacker.revision() > before);
    assert!(
        stacker
            .session
            .library()
            .items()
            .iter()
            .any(|i| matches!(i.state, ItemState::Ready(_))),
        "the thumbnail event was applied"
    );
}

#[test]
fn refused_command_returns_error_and_changes_nothing() {
    let dir = temp_dir("api_refused");
    bracket(&dir, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker.execute(Command::OpenFolder(dir.clone())).unwrap();
    stacker
        .execute(Command::SelectItem {
            item: ItemId(1),
            mode: SelectMode::Single,
        })
        .unwrap();
    let revision = stacker.revision();

    let missing = dir.join("no-such-folder");
    assert!(matches!(
        stacker.execute(Command::OpenFolder(missing)),
        Err(ApiError::FolderUnreadable(_))
    ));
    assert_eq!(
        stacker.execute(Command::SelectItem {
            item: ItemId(40),
            mode: SelectMode::Single
        }),
        Err(ApiError::UnknownItem(ItemId(40)))
    );
    assert!(matches!(
        stacker.execute(Command::OpenSubfolder("nope".into())),
        Err(ApiError::Blocked(_))
    ));
    stacker.execute(Command::ClearSelection).unwrap();
    assert!(matches!(
        stacker.execute(Command::NewGroupFromSelection),
        Err(ApiError::Blocked(_))
    ));

    // The listing and the revision are as the last accepted command left them.
    assert_eq!(stacker.session.current_dir(), Some(dir.as_path()));
    assert_eq!(stacker.session.library().items().len(), 3);
    assert!(stacker.session.library().groups().is_empty());
    assert_eq!(
        stacker.revision(),
        revision + 1,
        "only ClearSelection counts"
    );
}

#[test]
fn api_unknown_group_changes_nothing() {
    let dir = temp_dir("api_unknown_group");
    bracket(&dir, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker.execute(Command::OpenFolder(dir)).unwrap();
    stacker
        .execute(Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Single,
        })
        .unwrap();
    stacker.execute(Command::NewGroupFromSelection).unwrap();
    let revision = stacker.revision();
    let ghost = GroupId(99);

    for command in [
        Command::DeleteGroup(ghost),
        Command::SetGroupChecked {
            group: ghost,
            checked: true,
        },
        Command::DropOnGroup {
            dragged: ItemId(1),
            group: ghost,
        },
    ] {
        assert_eq!(stacker.execute(command), Err(ApiError::UnknownGroup(ghost)));
    }
    assert_eq!(stacker.revision(), revision);
    assert_eq!(stacker.session.library().groups().len(), 1);
    assert_eq!(stacker.session.library().groups()[0].members, [ItemId(0)]);
    assert!(!stacker.session.library().groups()[0].selected);
    assert_eq!(
        stacker.session.library().item(ItemId(1)).unwrap().group,
        None
    );
}
