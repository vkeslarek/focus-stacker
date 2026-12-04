//! The browser presenters through the facade: toolbar, cards, empty state and
//! status bar (Browser AC 3, 4, 6, 19).

use stacker_core::align::model::Transform;
use stacker_core::api::*;
use stacker_core::image::Size;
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

/// `n` identical frames one second apart: they form one group.
fn bracket(dir: &Path, n: usize) {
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

fn stacker() -> Stacker {
    Stacker::new(Arc::new(|| {}))
}

fn pump_until(s: &mut Stacker, what: &str, mut done: impl FnMut(&Stacker) -> bool) {
    let start = Instant::now();
    while !done(s) {
        assert!(start.elapsed() < Duration::from_secs(60), "timeout: {what}");
        s.pump();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn api_loading_card_copy() {
    let dir = temp_dir("apib_loading");
    bracket(&dir, 5);
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    let view = s.browser();
    assert_eq!(
        view.callout,
        Some(CalloutView::Info {
            title: "5 photos, nothing grouped yet".into(),
            body: "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.".into(),
        })
    );
    assert_eq!(
        view.toolbar.group_button,
        GroupButtonView::Idle {
            label: "Group Automatically".into(),
            emphasized: true
        }
    );
    assert_eq!(view.empty, None);
    assert_eq!(view.toolbar.stack_action, None);
}

#[test]
fn api_grouping_card_copy_and_progress() {
    let dir = temp_dir("apib_grouping");
    bracket(&dir, 5);
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    s.execute(Command::GroupAutomatically).unwrap();

    let mut seen_running = false;
    pump_until(&mut s, "grouping", |s| {
        let view = s.browser();
        if let Some(CalloutView::Progress {
            title,
            body,
            value_text,
            fraction,
            stop_label,
        }) = view.callout
        {
            seen_running = true;
            assert_eq!(title, "Grouping 5 photos…");
            assert_eq!(
                body,
                "Comparing capture times and framing. Keep browsing while the folder is grouped."
            );
            assert_eq!(stop_label, "Stop");
            assert!((0.0..=1.0).contains(&fraction));
            assert_eq!(
                value_text,
                format!("{}%", (fraction * 100.0).round() as u32)
            );
            match view.toolbar.group_button {
                GroupButtonView::Running {
                    label,
                    value_text: button_text,
                    fraction: button_fraction,
                } => {
                    assert_eq!(label, "Grouping…");
                    assert_eq!(button_text, value_text);
                    assert_eq!(button_fraction, fraction);
                }
                other => panic!("the button must show progress, got {other:?}"),
            }
            assert_eq!(view.status.summary, "5 photos · grouping…");
            false
        } else {
            true
        }
    });
    assert!(seen_running, "the card shows from the request on");
    let done = s.browser();
    assert_eq!(done.callout, None);
    assert_eq!(
        done.toolbar.group_button,
        GroupButtonView::Idle {
            label: "Group Automatically".into(),
            emphasized: false
        }
    );
    assert_eq!(done.status.summary, "5 photos · 1 group · 0 ungrouped");
}

#[test]
fn api_empty_folder_copy() {
    let dir = temp_dir("apib_empty");
    std::fs::create_dir(dir.join("Alps")).unwrap();
    std::fs::create_dir(dir.join("Coast")).unwrap();
    bracket(&dir.join("Coast"), 3);
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    let view = s.browser();
    assert_eq!(
        view.empty,
        Some(EmptyView {
            title: "No images in this folder".into(),
            body: "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.".into(),
            action_label: "Open folder…".into(),
        })
    );
    assert_eq!(view.callout, None);
    assert_eq!(
        view.folders,
        [
            FolderTileView {
                name: "Alps".into(),
                meta: "0 photos".into()
            },
            FolderTileView {
                name: "Coast".into(),
                meta: "3 photos".into()
            },
        ]
    );
}

#[test]
fn api_status_bar_copy() {
    // Empty folder: "No images · <f> folder(s)".
    let empty = temp_dir("apib_status_empty");
    std::fs::create_dir(empty.join("a")).unwrap();
    std::fs::create_dir(empty.join("b")).unwrap();
    let mut s = stacker();
    s.execute(Command::OpenFolder(empty)).unwrap();
    assert_eq!(s.browser().status.summary, "No images · 2 folders");
    let one = temp_dir("apib_status_one_folder");
    std::fs::create_dir(one.join("a")).unwrap();
    s.execute(Command::OpenFolder(one)).unwrap();
    assert_eq!(s.browser().status.summary, "No images · 1 folder");

    // Not grouped, grouping, grouped.
    let dir = temp_dir("apib_status");
    bracket(&dir, 5);
    s.execute(Command::OpenFolder(dir)).unwrap();
    assert_eq!(s.browser().status.summary, "5 photos · not grouped yet");
    assert_eq!(s.browser().status.selection, None);
    s.execute(Command::GroupAutomatically).unwrap();
    assert_eq!(s.browser().status.summary, "5 photos · grouping…");
    pump_until(&mut s, "grouping", |s| s.browser().callout.is_none());
    assert_eq!(
        s.browser().status.summary,
        "5 photos · 1 group · 0 ungrouped"
    );

    // Selection text, singular and plural.
    s.execute(Command::SelectItem {
        item: ItemId(0),
        mode: SelectMode::Single,
    })
    .unwrap();
    assert_eq!(
        s.browser().status.selection.as_deref(),
        Some("1 frame selected")
    );
    s.execute(Command::SelectItem {
        item: ItemId(3),
        mode: SelectMode::Range,
    })
    .unwrap();
    assert_eq!(
        s.browser().status.selection.as_deref(),
        Some("4 frames selected")
    );
    s.execute(Command::ClearSelection).unwrap();
    assert_eq!(s.browser().status.selection, None);

    // The thumbnail slider's range (Browser AC 20).
    let status = s.browser().status;
    assert_eq!(status.thumbnails_label, "Thumbnails");
    assert_eq!(
        (
            status.thumbnail_min,
            status.thumbnail_max,
            status.thumbnail_step,
            status.thumbnail_size
        ),
        (96, 200, 4, 132)
    );
}
