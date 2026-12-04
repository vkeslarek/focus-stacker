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

#[test]
fn api_group_header_copy() {
    let dir = temp_dir("apib_header");
    bracket(&dir, 5);
    let broken = dir.join("broken.cr3");
    files::corrupt_file(&broken).unwrap();
    files::set_mtime(&broken, 2_000_000).unwrap();
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    for (item, mode) in [(0, SelectMode::Single), (2, SelectMode::Range)] {
        s.execute(Command::SelectItem {
            item: ItemId(item),
            mode,
        })
        .unwrap();
    }
    s.execute(Command::NewGroupFromSelection).unwrap();

    let view = s.browser();
    let [group, ungrouped] = &view.sections[..] else {
        panic!("a group and Ungrouped, got {:?}", view.sections);
    };
    assert_eq!(group.title, "Group 1");
    assert_eq!(group.count_text, "3 frames");
    assert_eq!(group.range_text.as_deref(), Some("f0.png – f2.png"));
    assert_eq!(
        group.check,
        Some(CheckView {
            checked: false,
            enabled: true,
            label: "Select Group 1".into()
        })
    );
    assert_eq!(
        group.delete,
        Some(ActionView {
            label: "Delete group".into(),
            enabled: true,
            tooltip: Some("Delete group (frames go back to Ungrouped)".into())
        })
    );
    assert_eq!(
        (
            group.chip.clone(),
            group.lock_note.clone(),
            group.reveal.clone()
        ),
        (None, None, None)
    );
    assert!(group.accepts_drop);
    assert_eq!(group.tiles.len(), 3);

    // Ungrouped: a title, a count, no checkbox, no delete, the decode error.
    assert_eq!(ungrouped.key, SectionKey::Ungrouped);
    assert_eq!(ungrouped.title, "Ungrouped");
    assert_eq!(ungrouped.count_text, "3 photos");
    assert_eq!(
        (ungrouped.check.clone(), ungrouped.delete.clone()),
        (None, None)
    );
    let error = ungrouped
        .tiles
        .iter()
        .find(|t| t.name == "broken.cr3")
        .unwrap();
    match &error.state {
        TileState::Error {
            badge,
            title,
            message,
        } => {
            assert_eq!(badge, "Can't decode");
            assert_eq!(title, "Couldn't decode broken.cr3");
            assert!(!message.is_empty(), "the decoder's message");
        }
        other => panic!("expected the error state, got {other:?}"),
    }
    assert_eq!(error.accessible_label, "Couldn't decode broken.cr3");

    // Ticking the group's box shows in the next snapshot.
    s.execute(Command::SetGroupChecked {
        group: GroupId(1),
        checked: true,
    })
    .unwrap();
    assert!(s.browser().sections[0].check.as_ref().unwrap().checked);

    // The Ungrouped header counts thumbnails while they load, then stops.
    pump_until(&mut s, "previews", |s| {
        let view = s.browser();
        match &view.sections.last().unwrap().loading {
            Some(p) => {
                assert_eq!(p.label, "Loading previews");
                assert!(p.value_text.ends_with(" / 6"), "{}", p.value_text);
                false
            }
            None => true,
        }
    });
    assert!(s.browser().sections.iter().all(|sec| {
        sec.tiles
            .iter()
            .all(|t| t.name == "broken.cr3" || t.state == TileState::Ready)
    }));
}

#[test]
fn api_selection_bar_copy_and_enabled() {
    let dir = temp_dir("apib_selection");
    bracket(&dir, 5);
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    assert_eq!(s.browser().selection, None, "nothing selected, no bar");
    for (item, mode) in [(0, SelectMode::Single), (1, SelectMode::Range)] {
        s.execute(Command::SelectItem {
            item: ItemId(item),
            mode,
        })
        .unwrap();
    }
    s.execute(Command::NewGroupFromSelection).unwrap();

    // Only ungrouped frames are selected: Remove is disabled.
    s.execute(Command::SelectItem {
        item: ItemId(3),
        mode: SelectMode::Single,
    })
    .unwrap();
    let bar = s.browser().selection.expect("the bar shows");
    let action = |label: &str, enabled| ActionView {
        label: label.into(),
        enabled,
        tooltip: None,
    };
    assert_eq!(
        bar,
        SelectionView {
            text: "1 frame selected".into(),
            new_group: action("New group from selection", true),
            remove: action("Remove from group", false),
            clear: action("Clear selection", true),
        }
    );

    // A grouped frame in the selection enables Remove.
    s.execute(Command::SelectItem {
        item: ItemId(0),
        mode: SelectMode::Toggle,
    })
    .unwrap();
    let bar = s.browser().selection.unwrap();
    assert_eq!(bar.text, "2 frames selected");
    assert_eq!(bar.remove, action("Remove from group", true));

    // A dialog hides the bar until it is answered.
    s.execute(Command::GroupAutomatically).unwrap();
    assert!(s.confirmation().is_some());
    assert_eq!(s.browser().selection, None);
    s.execute(Command::Dismiss).unwrap();
    assert!(s.browser().selection.is_some());

    s.execute(Command::ClearSelection).unwrap();
    assert_eq!(s.browser().selection, None);
}

#[test]
fn api_drag_preview_caption_and_hint() {
    let dir = temp_dir("apib_drag");
    bracket(&dir, 6);
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    pump_until(&mut s, "thumbnails", |s| {
        s.browser().sections.iter().all(|sec| {
            sec.tiles
                .iter()
                .all(|t| !matches!(t.state, TileState::Loading))
        })
    });
    for (item, mode) in [(0, SelectMode::Single), (1, SelectMode::Range)] {
        s.execute(Command::SelectItem {
            item: ItemId(item),
            mode,
        })
        .unwrap();
    }
    s.execute(Command::NewGroupFromSelection).unwrap();

    // Browser AC 7: the selection moves when it holds the dragged tile.
    for item in 2..=5 {
        s.execute(Command::SelectItem {
            item: ItemId(item),
            mode: if item == 2 {
                SelectMode::Single
            } else {
                SelectMode::Toggle
            },
        })
        .unwrap();
    }
    let drag = s.drag_preview(ItemId(3), GroupId(1));
    assert_eq!(
        drag,
        DragPreview {
            allowed: true,
            count: 4,
            images: vec![ItemId(2), ItemId(3), ItemId(4)],
            caption: "Move 4 frames to Group 1".into(),
            drop_hint: "Drop to add 4 frames to Group 1".into(),
        }
    );

    // A tile outside the selection drags alone.
    let drag = s.drag_preview(ItemId(0), GroupId(1));
    assert_eq!((drag.count, drag.images), (1, vec![ItemId(0)]));
    assert_eq!(drag.caption, "Move 1 frame to Group 1");
    assert_eq!(drag.drop_hint, "Drop to add 1 frame to Group 1");

    // A group that does not exist accepts nothing.
    assert!(!s.drag_preview(ItemId(3), GroupId(9)).allowed);
}

#[test]
fn api_thumbnail_returns_the_decoded_preview() {
    let dir = temp_dir("apib_thumbnail");
    bracket(&dir, 2);
    let mut s = stacker();
    s.execute(Command::OpenFolder(dir)).unwrap();
    assert_eq!(s.thumbnail(ItemId(0)), None, "nothing is decoded yet");
    pump_until(&mut s, "a thumbnail", |s| s.thumbnail(ItemId(0)).is_some());
    let t = s.thumbnail(ItemId(0)).unwrap();
    assert!(t.width > 0 && t.height > 0);
    assert_eq!(t.rgba.len(), (t.width * t.height * 4) as usize);
    assert_eq!(s.thumbnail(ItemId(40)), None, "an unknown photo has none");
}
