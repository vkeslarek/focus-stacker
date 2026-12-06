//! Unit tests of the facade: they may look at the session behind it.

use super::*;
use crate::align::model::Transform;
use crate::image::Size;
use crate::library::ItemState;
use crate::stack::batch::GroupRunState;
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

fn owned_clone_debug_eq<T: 'static + Clone + std::fmt::Debug + PartialEq>(value: T) {
    let copy = value.clone();
    assert_eq!(value, copy);
    assert!(!format!("{value:?}").is_empty());
}

#[test]
fn view_data_is_owned_clone_partial_eq() {
    let action = ActionView {
        label: "Delete group".into(),
        enabled: false,
        tooltip: Some("Locked while this group is in the stacking batch".into()),
    };
    let section = SectionView {
        key: SectionKey::Group(GroupId(1)),
        title: "Group 1".into(),
        count_text: "3 frames".into(),
        range_text: Some("a.cr3 – c.cr3".into()),
        check: Some(CheckView {
            checked: true,
            enabled: false,
            label: "Select Group 1".into(),
        }),
        chip: Some(ChipView {
            label: "Stacked".into(),
            tone: Tone::Success,
        }),
        lock_note: None,
        reveal: Some(action.clone()),
        delete: Some(action.clone()),
        loading: None,
        accepts_drop: true,
        tiles: vec![TileView {
            item: ItemId(0),
            name: "a.cr3".into(),
            state: TileState::Error {
                badge: "!".into(),
                title: "Couldn't decode a.cr3".into(),
                message: "bad header".into(),
            },
            selected: false,
            interactive: false,
            accessible_label: "a.cr3".into(),
        }],
    };
    let edited = SectionView {
        title: "Group 2".into(),
        ..section.clone()
    };
    assert_ne!(section, edited, "equality compares the fields");
    owned_clone_debug_eq(section);
    owned_clone_debug_eq(action);
    owned_clone_debug_eq(Thumbnail {
        width: 1,
        height: 1,
        rgba: Arc::from(vec![0u8; 4]),
    });
    owned_clone_debug_eq(WizardBody::Frames(FramesView {
        intro: "x".into(),
        groups: Vec::new(),
    }));
    owned_clone_debug_eq(RunDetail::Failure { reason: "x".into() });
    owned_clone_debug_eq(ParamView::Segmented {
        key: ParamKey::ActivityWindow,
        label: "Window".into(),
        options: vec![SegmentView {
            label: "3".into(),
            value: 3.0,
            selected: true,
        }],
        help: String::new(),
        modified: false,
    });
    owned_clone_debug_eq(ChoiceGroupView {
        title: "t".into(),
        description: "d".into(),
        options: vec![ChoiceView {
            key: FusionChoice::Pyramid,
            label: "l".into(),
            description: "d".into(),
            default_label: None,
            selected: true,
        }],
    });
}

/// Opens `dir` with three frames and makes them Group 1.
fn open_with_group(dir: &Path) -> Stacker {
    bracket(dir, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker
        .execute(Command::OpenFolder(dir.to_path_buf()))
        .unwrap();
    stacker
        .execute(Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Single,
        })
        .unwrap();
    stacker
        .execute(Command::SelectItem {
            item: ItemId(2),
            mode: SelectMode::Range,
        })
        .unwrap();
    stacker.execute(Command::NewGroupFromSelection).unwrap();
    stacker
}

#[test]
fn confirmation_held_until_confirm_or_dismiss() {
    // Regroup after a manual edit.
    let dir = temp_dir("api_confirm_regroup");
    let mut stacker = open_with_group(&dir);
    assert_eq!(stacker.confirmation(), None);
    let Ok(Outcome::NeedsConfirmation(asked)) = stacker.execute(Command::GroupAutomatically) else {
        panic!("manual edits must be confirmed first");
    };
    assert_eq!(asked.kind, ConfirmKind::Regroup);
    assert_eq!(stacker.confirmation(), Some(asked.clone()));
    assert!(
        !stacker.session.grouping_running(),
        "nothing starts before the answer"
    );

    assert_eq!(stacker.execute(Command::Dismiss), Ok(Outcome::Done));
    assert_eq!(stacker.confirmation(), None);
    assert!(!stacker.session.grouping_running());
    assert_eq!(stacker.session.library().groups().len(), 1, "groups kept");

    stacker.execute(Command::GroupAutomatically).unwrap();
    assert_eq!(stacker.confirmation(), Some(asked));
    assert_eq!(stacker.execute(Command::Confirm), Ok(Outcome::Done));
    assert_eq!(stacker.confirmation(), None);
    assert!(
        stacker.session.grouping_running(),
        "Confirm starts grouping"
    );
    assert_eq!(
        stacker.execute(Command::Confirm),
        Err(ApiError::NoConfirmation)
    );
    assert_eq!(
        stacker.execute(Command::Dismiss),
        Err(ApiError::NoConfirmation)
    );

    // Leaving a folder while a batch runs.
    let dir = temp_dir("api_confirm_leave");
    let other = temp_dir("api_confirm_leave_other");
    bracket(&other, 2);
    let mut stacker = open_with_group(&dir);
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mut().unwrap().advance().unwrap();
    stacker.session.start_processing().unwrap();
    assert!(stacker.session.batch_running());

    let Ok(Outcome::NeedsConfirmation(asked)) = stacker.execute(Command::OpenFolder(other.clone()))
    else {
        panic!("leaving during a batch must be confirmed first");
    };
    assert_eq!(asked.kind, ConfirmKind::LeaveDuringBatch);
    assert_eq!(stacker.confirmation(), Some(asked));
    assert_eq!(stacker.session.current_dir(), Some(dir.as_path()));

    assert_eq!(stacker.execute(Command::Dismiss), Ok(Outcome::Done));
    assert_eq!(stacker.confirmation(), None);
    assert_eq!(stacker.session.current_dir(), Some(dir.as_path()));
    assert!(
        stacker.session.batch_running(),
        "Keep stacking keeps the batch"
    );

    stacker.execute(Command::OpenFolder(other.clone())).unwrap();
    assert_eq!(stacker.execute(Command::Confirm), Ok(Outcome::Done));
    assert_eq!(stacker.confirmation(), None);
    assert_eq!(stacker.session.current_dir(), Some(other.as_path()));
    assert_eq!(stacker.session.library().items().len(), 2);
}

#[test]
fn platform_actions_return_effects() {
    let dir = temp_dir("api_effects");
    let mut stacker = open_with_group(&dir);
    let output = dir.join("stacked").join("f0_stack.tif");
    stacker.shell.record_output(
        GroupId(1),
        output.clone(),
        vec![ItemId(0), ItemId(1), ItemId(2)],
    );

    assert_eq!(
        stacker.execute(Command::RevealGroupOutput(GroupId(1))),
        Ok(Outcome::Effect(Effect::RevealPath(output)))
    );
    assert_eq!(
        stacker.execute(Command::OpenOutputFolder),
        Ok(Outcome::Effect(Effect::OpenPath(dir.join("stacked"))))
    );
    assert!(
        !dir.join("stacked").exists(),
        "the core touches no platform or disk"
    );
}

#[test]
fn api_unreadable_folder_sets_alert() {
    let dir = temp_dir("api_alert");
    bracket(&dir, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker.execute(Command::OpenFolder(dir.clone())).unwrap();
    assert_eq!(stacker.shell.alert, None);

    let result = stacker.execute(Command::OpenFolder(dir.join("nope")));
    assert!(matches!(result, Err(ApiError::FolderUnreadable(_))));
    let alert = stacker.shell.alert.clone().expect("an alert is set");
    assert_eq!(alert.title, "Couldn't open nope");
    assert!(
        alert.message.contains("No such file or directory"),
        "the OS message: {}",
        alert.message
    );
    // The previous listing stays.
    assert_eq!(stacker.session.current_dir(), Some(dir.as_path()));
    assert_eq!(stacker.session.library().items().len(), 3);

    // The next successful navigation clears it.
    stacker.execute(Command::OpenFolder(dir)).unwrap();
    assert_eq!(stacker.shell.alert, None);
}

#[test]
fn reveal_and_open_return_effects() {
    let dir = temp_dir("api_reveal");
    let mut stacker = open_with_group(&dir);
    let output = dir.join("stacked").join("f0_stack.tif");
    stacker.shell.record_output(
        GroupId(1),
        output.clone(),
        vec![ItemId(0), ItemId(1), ItemId(2)],
    );
    assert_eq!(
        stacker.execute(Command::RevealOutput(GroupId(1))),
        Ok(Outcome::Effect(Effect::RevealPath(output)))
    );

    // A group without a stacked file, and one that does not exist, are refused.
    stacker.shell.outputs.clear();
    let revision = stacker.revision();
    assert_eq!(
        stacker.execute(Command::RevealOutput(GroupId(1))),
        Err(ApiError::NoOutput(GroupId(1)))
    );
    assert_eq!(
        stacker.execute(Command::RevealOutput(GroupId(9))),
        Err(ApiError::UnknownGroup(GroupId(9)))
    );
    assert_eq!(stacker.revision(), revision);
}

#[test]
fn api_stop_grouping_command_reaches_the_session() {
    let dir = temp_dir("api_stop_grouping");
    let mut stacker = open_with_group(&dir);
    assert_eq!(
        stacker.execute(Command::StopGrouping),
        Err(ApiError::Blocked("Grouping is not running".into()))
    );
    let Ok(Outcome::NeedsConfirmation(_)) = stacker.execute(Command::GroupAutomatically) else {
        panic!("manual edits ask first");
    };
    stacker.execute(Command::Confirm).unwrap();
    assert!(stacker.session.grouping_running());
    assert_eq!(stacker.execute(Command::StopGrouping), Ok(Outcome::Done));
    assert!(!stacker.session.grouping_running());
    assert_eq!(stacker.session.library().groups().len(), 1);
}

#[test]
fn api_focus_stacking_hidden_during_batch() {
    let dir = temp_dir("api_hidden_stack");
    let mut stacker = open_with_group(&dir);
    assert_eq!(
        stacker.browser().toolbar.stack_action,
        None,
        "nothing checked yet"
    );
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    assert_eq!(
        stacker.browser().toolbar.stack_action,
        Some(StackActionView {
            label: "Focus stacking".into(),
            count: 1
        })
    );
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mut().unwrap().advance().unwrap();
    stacker.session.start_processing().unwrap();
    assert!(stacker.session.batch_running());
    // U13: starting the batch unchecks its groups, and the action is gone.
    assert!(!stacker.session.library().groups()[0].selected);
    assert!(stacker.session.library().selected_groups().is_empty());
    assert_eq!(stacker.browser().toolbar.stack_action, None);
}

#[test]
fn api_done_group_header_shows_stacked_and_show_file() {
    let dir = temp_dir("api_done_header");
    let mut stacker = open_with_group(&dir);
    assert_eq!(stacker.browser().sections[0].chip, None);
    let output = dir.join("stacked").join("f0_stack.tif");
    stacker.shell.record_output(
        GroupId(1),
        output.clone(),
        vec![ItemId(0), ItemId(1), ItemId(2)],
    );

    let header = stacker.browser().sections.remove(0);
    assert_eq!(
        header.chip,
        Some(ChipView {
            label: "Stacked".into(),
            tone: Tone::Success
        })
    );
    assert_eq!(
        header.reveal,
        Some(ActionView {
            label: "Show f0_stack.tif".into(),
            enabled: true,
            tooltip: None
        })
    );
    assert_eq!(
        stacker.execute(Command::RevealGroupOutput(GroupId(1))),
        Ok(Outcome::Effect(Effect::RevealPath(output)))
    );

    // Changing the group's members takes the chip and the button away (U12).
    stacker
        .execute(Command::SelectItem {
            item: ItemId(2),
            mode: SelectMode::Single,
        })
        .unwrap();
    stacker.execute(Command::RemoveSelectionFromGroup).unwrap();
    let header = stacker.browser().sections.remove(0);
    assert_eq!((header.chip, header.reveal), (None, None));
    assert_eq!(
        stacker.execute(Command::RevealGroupOutput(GroupId(1))),
        Err(ApiError::NoOutput(GroupId(1)))
    );
}

#[test]
fn api_locked_group_tooltip_and_flags() {
    let dir = temp_dir("api_locked_flags");
    let mut stacker = open_with_group(&dir);
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mut().unwrap().advance().unwrap();
    stacker.session.start_processing().unwrap();

    let view = stacker.browser();
    let group = &view.sections[0];
    assert_eq!(group.lock_note.as_deref(), Some("Locked while stacking"));
    assert_eq!(
        group.check,
        Some(CheckView {
            checked: false,
            enabled: false,
            label: "Select Group 1".into()
        })
    );
    assert_eq!(
        group.delete,
        Some(ActionView {
            label: "Delete group".into(),
            enabled: false,
            tooltip: Some("Locked while this group is in the stacking batch".into())
        })
    );
    assert!(!group.accepts_drop);
    assert_eq!(group.tiles.len(), 3);
    assert!(group.tiles.iter().all(|t| !t.interactive));

    // The commands the controls would send are refused.
    assert_eq!(
        stacker.execute(Command::SelectItem {
            item: ItemId(0),
            mode: SelectMode::Single
        }),
        Err(ApiError::GroupLocked(GroupId(1)))
    );
    assert_eq!(
        stacker.execute(Command::DeleteGroup(GroupId(1))),
        Err(ApiError::GroupLocked(GroupId(1)))
    );
    assert_eq!(
        stacker.execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: false
        }),
        Err(ApiError::GroupLocked(GroupId(1)))
    );
    // With the wizard open the selection bar stays hidden.
    assert_eq!(stacker.browser().selection, None);
}

/// Three two-frame groups, all checked, with the batch started on the wizard.
/// The worker's events stay unread: the test sets the run states itself.
fn started_batch_of_three(dir: &Path) -> Stacker {
    bracket(dir, 6);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker
        .execute(Command::OpenFolder(dir.to_path_buf()))
        .unwrap();
    for first in [0, 2, 4] {
        for (item, mode) in [(first, SelectMode::Single), (first + 1, SelectMode::Range)] {
            stacker
                .execute(Command::SelectItem {
                    item: ItemId(item),
                    mode,
                })
                .unwrap();
        }
        stacker.execute(Command::NewGroupFromSelection).unwrap();
    }
    for g in 1..=3 {
        stacker
            .execute(Command::SetGroupChecked {
                group: GroupId(g),
                checked: true,
            })
            .unwrap();
    }
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mut().unwrap().advance().unwrap();
    stacker.session.start_processing().unwrap();
    stacker
}

fn run_event(stacker: &mut Stacker, event: crate::stack::batch::BatchEvent) {
    stacker.session.wizard_mut().unwrap().apply_batch(event);
}

#[test]
fn api_batch_bar_and_locked_chips() {
    use crate::stack::batch::BatchEvent;
    let dir = temp_dir("api_batch_bar");
    let mut stacker = started_batch_of_three(&dir);
    assert_eq!(stacker.batch_bar(), None, "the wizard is not minimized");
    stacker.shell.wizard_minimized = true;

    // Group 1 done, Group 2 aligning at 62%, Group 3 queued.
    let output = dir.join("stacked").join("f0_stack.tif");
    run_event(
        &mut stacker,
        BatchEvent::State {
            group: GroupId(1),
            state: GroupRunState::Done {
                output: output.clone(),
            },
        },
    );
    stacker.session.unlock_group(GroupId(1)); // as `pump` does for a final group
    run_event(
        &mut stacker,
        BatchEvent::State {
            group: GroupId(2),
            state: GroupRunState::Aligning,
        },
    );
    run_event(
        &mut stacker,
        BatchEvent::Progress {
            group: GroupId(2),
            progress: 0.62,
        },
    );

    let bar = stacker.batch_bar().expect("the bar shows while minimized");
    assert_eq!(bar.title, "Focus stacking");
    assert_eq!(bar.detail, "Group 2 · Aligning…");
    assert_eq!(bar.done_text, "1 of 3 done");
    assert_eq!(
        (bar.fraction * 100.0).round() as u32,
        54,
        "(1 + 0.62 + 0) / 3"
    );
    assert!(bar.running);
    assert_eq!(bar.show.label, "Show");
    assert_eq!(
        bar.cancel.as_ref().map(|c| c.label.as_str()),
        Some("Cancel")
    );

    let chips: Vec<_> = stacker
        .browser()
        .sections
        .iter()
        .filter(|s| matches!(s.key, SectionKey::Group(_)))
        .map(|s| s.chip.clone().map(|c| (c.label, c.tone)))
        .collect();
    assert_eq!(
        chips,
        [
            Some(("Stacked".to_owned(), Tone::Success)),
            Some(("Aligning".to_owned(), Tone::Accent)),
            Some(("Queued".to_owned(), Tone::Muted)),
        ]
    );

    run_event(
        &mut stacker,
        BatchEvent::State {
            group: GroupId(2),
            state: GroupRunState::Fusing,
        },
    );
    assert_eq!(stacker.batch_bar().unwrap().detail, "Group 2 · Fusing…");
    assert_eq!(
        stacker.browser().sections[1].chip.as_ref().unwrap().label,
        "Fusing"
    );
    stacker.session.cancel_batch();
}

#[test]
fn api_minimized_batch_end_bar() {
    use crate::stack::batch::BatchEvent;
    let dir = temp_dir("api_batch_end_bar");
    let mut stacker = started_batch_of_three(&dir);
    stacker.shell.wizard_minimized = true;
    let done = |n: u32| BatchEvent::State {
        group: GroupId(n),
        state: GroupRunState::Done {
            output: PathBuf::from(format!("stacked/g{n}_stack.tif")),
        },
    };
    run_event(&mut stacker, done(1));
    run_event(&mut stacker, done(2));
    run_event(
        &mut stacker,
        BatchEvent::State {
            group: GroupId(3),
            state: GroupRunState::Failed {
                reason: "too dark".into(),
            },
        },
    );
    let bar = stacker.batch_bar().expect("the bar stays after the end");
    assert_eq!(bar.title, "Focus stacking");
    assert_eq!(bar.detail, "2 stacked · 1 failed");
    assert_eq!(bar.done_text, "2 of 3 done");
    assert_eq!(bar.fraction, 1.0);
    assert!(!bar.running);
    assert_eq!(bar.show.label, "Show");
    assert!(bar.show.enabled);
    assert_eq!(bar.cancel, None, "nothing left to cancel");

    // A cancelled batch reads "<s> stacked · <c> cancelled".
    let dir = temp_dir("api_batch_end_bar_cancel");
    let mut stacker = started_batch_of_three(&dir);
    stacker.shell.wizard_minimized = true;
    run_event(&mut stacker, done(1));
    for n in [2, 3] {
        run_event(
            &mut stacker,
            BatchEvent::State {
                group: GroupId(n),
                state: GroupRunState::Cancelled,
            },
        );
    }
    assert_eq!(
        stacker.batch_bar().unwrap().detail,
        "1 stacked · 2 cancelled"
    );
}

#[test]
fn api_regroup_confirmation_copy() {
    let dir = temp_dir("api_regroup_copy");
    let mut stacker = open_with_group(&dir);
    assert_eq!(
        stacker.execute(Command::GroupAutomatically),
        Ok(Outcome::NeedsConfirmation(Confirmation {
            kind: ConfirmKind::Regroup,
            title: "Regroup will replace your manual edits".into(),
            body: "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.".into(),
            cancel_label: "Keep my groups".into(),
            confirm_label: "Regroup".into(),
            destructive: true,
        }))
    );
}

#[test]
fn api_nav_confirm_copy() {
    use crate::stack::batch::BatchEvent;
    let dir = temp_dir("api_nav_copy");
    let mut stacker = started_batch_of_three(&dir);
    let other = temp_dir("api_nav_copy_other");
    let state = |n: u32, state| BatchEvent::State {
        group: GroupId(n),
        state,
    };

    // Nothing saved yet: every group is cancelled.
    run_event(&mut stacker, state(1, GroupRunState::Aligning));
    let Ok(Outcome::NeedsConfirmation(asked)) = stacker.execute(Command::OpenFolder(other.clone()))
    else {
        panic!("leaving during a batch asks first");
    };
    assert_eq!(asked.kind, ConfirmKind::LeaveDuringBatch);
    assert_eq!(asked.title, "Cancel the stacking batch?");
    assert_eq!(
        asked.body,
        "Opening another folder stops the batch. Group 1 (aligning), Group 2 (queued) and Group 3 (queued) will be cancelled."
    );
    assert_eq!(asked.cancel_label, "Keep stacking");
    assert_eq!(asked.confirm_label, "Cancel batch and leave");
    assert!(asked.destructive, "the confirm button is the danger one");
    stacker.execute(Command::Dismiss).unwrap();

    // Group 1 saved, Group 2 running, Group 3 queued.
    run_event(
        &mut stacker,
        state(
            1,
            GroupRunState::Done {
                output: PathBuf::from("stacked/f0_stack.tif"),
            },
        ),
    );
    run_event(&mut stacker, state(2, GroupRunState::Fusing));
    let Ok(Outcome::NeedsConfirmation(asked)) = stacker.execute(Command::OpenFolder(other)) else {
        panic!("leaving during a batch asks first");
    };
    assert_eq!(
        asked.body,
        "Opening another folder stops the batch. Group 1 is already saved. Group 2 (fusing) and Group 3 (queued) will be cancelled."
    );
    stacker.session.cancel_batch();
}

#[test]
fn api_preferences_view_is_empty() {
    let stacker = Stacker::new(Arc::new(|| {}));
    // Destructuring names every field: a setting added later breaks this test.
    let PreferencesView { title, close } = stacker.preferences();
    assert_eq!(title, "Preferences");
    assert_eq!(
        close,
        ActionView {
            label: "Close".into(),
            enabled: true,
            tooltip: None
        }
    );
}
