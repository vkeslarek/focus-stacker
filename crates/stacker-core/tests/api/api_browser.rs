//! The browser presenters through the facade: toolbar, cards, empty state and
//! status bar (Browser AC 3, 4, 6, 19).

use stacker_core::api::*;
use stacker_core::testkit::files::TestFiles;
use stacker_core_fixtures::{SessionDriver, SyntheticBracket, TemporaryFolder};
use std::sync::Arc;

/// The facade as the browser tests open it, and the checks on a section header.
struct BrowserFacade;

impl BrowserFacade {
    /// A facade that has no wake-up callback.
    fn open_stacker() -> Stacker {
        Stacker::new(Arc::new(|| {}))
    }

    /// Asserts the header and the tiles of the group `Group 1` of three frames.
    fn assert_group_section(group: &SectionView) {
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
    }

    /// Asserts the header of Ungrouped, and the decode error of `broken.cr3` among its tiles.
    fn assert_ungrouped_section(ungrouped: &SectionView) {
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
            .find(|tile| tile.name == "broken.cr3")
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
    }
}

/// Before any grouping, the folder shows the "nothing grouped yet" card, an idle Group Automatically button that is emphasised, no empty state and no stack action
#[test]
fn api_loading_card_copy() {
    let directory = TemporaryFolder::create("apib_loading");
    SyntheticBracket::write_identical_frames(&directory, "f", 5, 1_000_000);
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    let view = stacker.browser();
    assert_eq!(
        view.callout,
        Some(CalloutView::Information {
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

/// While grouping runs, the card, the button and the status bar show the progress text and a fraction between 0 and 1, and when it ends the card goes and the status counts the group.
#[test]
fn api_grouping_card_copy_and_progress() {
    let directory = TemporaryFolder::create("apib_grouping");
    SyntheticBracket::write_identical_frames(&directory, "f", 5, 1_000_000);
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    stacker.execute(Command::GroupAutomatically).unwrap();

    let mut seen_running = false;
    SessionDriver::pump_stacker_until(&mut stacker, "grouping", |stacker| {
        let view = stacker.browser();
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
    let done = stacker.browser();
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

/// A folder without images shows the empty state with its copy and action, and lists its sub-folders with their photo counts.
#[test]
fn api_empty_folder_copy() {
    let directory = TemporaryFolder::create("apib_empty");
    std::fs::create_dir(directory.join("Alps")).unwrap();
    std::fs::create_dir(directory.join("Coast")).unwrap();
    SyntheticBracket::write_identical_frames(&directory.join("Coast"), "f", 3, 1_000_000);
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    let view = stacker.browser();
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
                details: "0 photos".into()
            },
            FolderTileView {
                name: "Coast".into(),
                details: "3 photos".into()
            },
        ]
    );
}

/// The status bar summarises an empty folder, an ungrouped, a grouping and a grouped folder, the selection in singular and plural, and the range of the thumbnail slider (Browser AC 20).
#[test]
fn api_status_bar_copy() {
    // Empty folder: "No images · <f> folder(s)".
    let empty = TemporaryFolder::create("apib_status_empty");
    std::fs::create_dir(empty.join("a")).unwrap();
    std::fs::create_dir(empty.join("b")).unwrap();
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(empty)).unwrap();
    assert_eq!(stacker.browser().status.summary, "No images · 2 folders");
    let one = TemporaryFolder::create("apib_status_one_folder");
    std::fs::create_dir(one.join("a")).unwrap();
    stacker.execute(Command::OpenFolder(one)).unwrap();
    assert_eq!(stacker.browser().status.summary, "No images · 1 folder");

    // Not grouped, grouping, grouped.
    let directory = TemporaryFolder::create("apib_status");
    SyntheticBracket::write_identical_frames(&directory, "f", 5, 1_000_000);
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    assert_eq!(
        stacker.browser().status.summary,
        "5 photos · not grouped yet"
    );
    assert_eq!(stacker.browser().status.selection, None);
    stacker.execute(Command::GroupAutomatically).unwrap();
    assert_eq!(stacker.browser().status.summary, "5 photos · grouping…");
    SessionDriver::pump_stacker_until(&mut stacker, "grouping", |stacker| {
        stacker.browser().callout.is_none()
    });
    assert_eq!(
        stacker.browser().status.summary,
        "5 photos · 1 group · 0 ungrouped"
    );

    // Selection text, singular and plural.
    stacker
        .execute(Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Single,
        })
        .unwrap();
    assert_eq!(
        stacker.browser().status.selection.as_deref(),
        Some("1 frame selected")
    );
    stacker
        .execute(Command::SelectItem {
            item: ItemId(3),
            mode: SelectMode::Range,
        })
        .unwrap();
    assert_eq!(
        stacker.browser().status.selection.as_deref(),
        Some("4 frames selected")
    );
    stacker.execute(Command::ClearSelection).unwrap();
    assert_eq!(stacker.browser().status.selection, None);

    // The thumbnail slider's range (Browser AC 20).
    let status = stacker.browser().status;
    assert_eq!(status.thumbnails_label, "Thumbnails");
    assert_eq!(
        (
            status.thumbnail_minimum,
            status.thumbnail_maximum,
            status.thumbnail_step,
            status.thumbnail_size
        ),
        (96, 200, 4, 132)
    );
}

/// A group header shows its title, count, range, check box and delete action, the Ungrouped header has none of the last two and shows the decode error of an undecodable file, and the Ungrouped header counts previews while they load
#[test]
fn api_group_header_copy() {
    let directory = TemporaryFolder::create("apib_header");
    SyntheticBracket::write_identical_frames(&directory, "f", 5, 1_000_000);
    let broken = directory.join("broken.cr3");
    TestFiles::corrupt_file(&broken).unwrap();
    TestFiles::set_modified_time(&broken, 2_000_000).unwrap();
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    for (item, mode) in [(0, SelectMode::Single), (2, SelectMode::Range)] {
        stacker
            .execute(Command::SelectItem {
                item: ItemId(item),
                mode,
            })
            .unwrap();
    }
    stacker.execute(Command::NewGroupFromSelection).unwrap();

    let view = stacker.browser();
    let [group, ungrouped] = &view.sections[..] else {
        panic!("a group and Ungrouped, got {:?}", view.sections);
    };
    BrowserFacade::assert_group_section(group);

    // Ungrouped: a title, a count, no checkbox, no delete, the decode error.
    BrowserFacade::assert_ungrouped_section(ungrouped);

    // Ticking the group's box shows in the next snapshot.
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    assert!(
        stacker.browser().sections[0]
            .check
            .as_ref()
            .unwrap()
            .checked
    );

    // The Ungrouped header counts thumbnails while they load, then stops.
    SessionDriver::pump_stacker_until(&mut stacker, "previews", |stacker| {
        let view = stacker.browser();
        match &view.sections.last().unwrap().loading {
            Some(progress) => {
                assert_eq!(progress.label, "Loading previews");
                assert!(
                    progress.value_text.ends_with(" / 6"),
                    "{}",
                    progress.value_text
                );
                false
            }
            None => true,
        }
    });
    assert!(stacker.browser().sections.iter().all(|section| {
        section
            .tiles
            .iter()
            .all(|tile| tile.name == "broken.cr3" || tile.state == TileState::Ready)
    }));
}

/// The selection bar shows with a selection and not without, enables Remove only when a grouped frame is selected, and is hidden while a dialog is open
#[test]
fn api_selection_bar_copy_and_enabled() {
    let directory = TemporaryFolder::create("apib_selection");
    SyntheticBracket::write_identical_frames(&directory, "f", 5, 1_000_000);
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    assert_eq!(
        stacker.browser().selection,
        None,
        "nothing selected, no bar"
    );
    for (item, mode) in [(0, SelectMode::Single), (1, SelectMode::Range)] {
        stacker
            .execute(Command::SelectItem {
                item: ItemId(item),
                mode,
            })
            .unwrap();
    }
    stacker.execute(Command::NewGroupFromSelection).unwrap();

    // Only ungrouped frames are selected: Remove is disabled.
    stacker
        .execute(Command::SelectItem {
            item: ItemId(3),
            mode: SelectMode::Single,
        })
        .unwrap();
    let bar = stacker.browser().selection.expect("the bar shows");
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
    stacker
        .execute(Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Toggle,
        })
        .unwrap();
    let bar = stacker.browser().selection.unwrap();
    assert_eq!(bar.text, "2 frames selected");
    assert_eq!(bar.remove, action("Remove from group", true));

    // A dialog hides the bar until it is answered.
    stacker.execute(Command::GroupAutomatically).unwrap();
    assert!(stacker.confirmation().is_some());
    assert_eq!(stacker.browser().selection, None);
    stacker.execute(Command::Dismiss).unwrap();
    assert!(stacker.browser().selection.is_some());

    stacker.execute(Command::ClearSelection).unwrap();
    assert_eq!(stacker.browser().selection, None);
}

/// The drag preview moves the whole selection when it holds the dragged tile and the tile alone otherwise, with the caption and the drop hint in singular and plural, and a group that does not exist accepts nothing (Browser AC 7).
#[test]
fn api_drag_preview_caption_and_hint() {
    let directory = TemporaryFolder::create("apib_drag");
    SyntheticBracket::write_identical_frames(&directory, "f", 6, 1_000_000);
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    SessionDriver::pump_stacker_until(&mut stacker, "thumbnails", |stacker| {
        stacker.browser().sections.iter().all(|section| {
            section
                .tiles
                .iter()
                .all(|tile| !matches!(tile.state, TileState::Loading))
        })
    });
    for (item, mode) in [(0, SelectMode::Single), (1, SelectMode::Range)] {
        stacker
            .execute(Command::SelectItem {
                item: ItemId(item),
                mode,
            })
            .unwrap();
    }
    stacker.execute(Command::NewGroupFromSelection).unwrap();

    // Browser AC 7: the selection moves when it holds the dragged tile.
    for item in 2..=5 {
        stacker
            .execute(Command::SelectItem {
                item: ItemId(item),
                mode: if item == 2 {
                    SelectMode::Single
                } else {
                    SelectMode::Toggle
                },
            })
            .unwrap();
    }
    let drag = stacker.drag_preview(ItemId(3), GroupId(1));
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
    let drag = stacker.drag_preview(ItemId(0), GroupId(1));
    assert_eq!((drag.count, drag.images), (1, vec![ItemId(0)]));
    assert_eq!(drag.caption, "Move 1 frame to Group 1");
    assert_eq!(drag.drop_hint, "Drop to add 1 frame to Group 1");

    // A group that does not exist accepts nothing.
    assert!(!stacker.drag_preview(ItemId(3), GroupId(9)).allowed);
}

/// The facade returns no thumbnail before one is decoded, then the decoded RGBA preview, and none for an unknown photo.
#[test]
fn api_thumbnail_returns_the_decoded_preview() {
    let directory = TemporaryFolder::create("apib_thumbnail");
    SyntheticBracket::write_identical_frames(&directory, "f", 2, 1_000_000);
    let mut stacker = BrowserFacade::open_stacker();
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    assert_eq!(stacker.thumbnail(ItemId(0)), None, "nothing is decoded yet");
    SessionDriver::pump_stacker_until(&mut stacker, "a thumbnail", |stacker| {
        stacker.thumbnail(ItemId(0)).is_some()
    });
    let tile = stacker.thumbnail(ItemId(0)).unwrap();
    assert!(tile.width > 0 && tile.height > 0);
    assert_eq!(tile.rgba.len(), (tile.width * tile.height * 4) as usize);
    assert_eq!(
        stacker.thumbnail(ItemId(40)),
        None,
        "an unknown photo has none"
    );
}
