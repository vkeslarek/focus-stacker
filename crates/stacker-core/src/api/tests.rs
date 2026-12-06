//! Unit tests of the facade: they may look at the session behind it.

use super::*;
use crate::align::model::Transform;
use crate::image::Size;
use crate::library::ItemState;
use crate::stack::batch::GroupRunState;
use crate::testkit::files::TestFiles;
use crate::testkit::scene::Scene;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The shared helpers of the facade's unit tests: temporary folders, frame brackets and started batches.
pub(super) struct FacadeFixtures;

impl FacadeFixtures {
    /// A fresh, empty folder `name` under the workspace's target directory.
    pub(super) fn temporary_directory(name: &str) -> PathBuf {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(name);
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    /// `n` identical frames one second apart.
    pub(super) fn bracket(directory: &Path, count: usize) {
        let image = Scene::render(
            &Scene::new(7),
            Size {
                width: 96,
                height: 64,
            },
            &Transform::identity(),
        );
        for index in 0..count {
            let path = directory.join(format!("f{index}.png"));
            TestFiles::write_image(&path, &image).unwrap();
            TestFiles::set_modified_time(&path, 1_000_000 + index as i64).unwrap();
        }
    }

    /// A waker that counts how often the worker threads call it.
    fn counting_waker() -> (Waker, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        (
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
            calls,
        )
    }

    /// Checks that a view-data value is owned, clones to an equal value and has a Debug text.
    fn owned_clone_debug_equal<T: 'static + Clone + std::fmt::Debug + PartialEq>(value: T) {
        let copy = value.clone();
        assert_eq!(value, copy);
        assert!(!format!("{value:?}").is_empty());
    }

    /// Opens `directory` with three frames and makes them Group 1.
    fn open_with_group(directory: &Path) -> Stacker {
        Self::bracket(directory, 3);
        let mut stacker = Stacker::new(Arc::new(|| {}));
        stacker
            .execute(Command::OpenFolder(directory.to_path_buf()))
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

    /// Three two-frame groups, all checked, with the batch started on the wizard.
    /// The worker's events stay unread: the test sets the run states itself.
    fn started_batch_of_three(directory: &Path) -> Stacker {
        Self::bracket(directory, 6);
        let mut stacker = Stacker::new(Arc::new(|| {}));
        stacker
            .execute(Command::OpenFolder(directory.to_path_buf()))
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
        for group in 1..=3 {
            stacker
                .execute(Command::SetGroupChecked {
                    group: GroupId(group),
                    checked: true,
                })
                .unwrap();
        }
        stacker.session.open_wizard().unwrap();
        stacker.session.wizard_mutable().unwrap().advance().unwrap();
        stacker.session.start_processing().unwrap();
        stacker
    }

    /// Applies a batch event to the wizard, as `pump` does for a worker event.
    fn run_event(stacker: &mut Stacker, event: crate::stack::batch::BatchEvent) {
        stacker.session.wizard_mutable().unwrap().apply_batch(event);
    }
}

/// A worker event wakes the UI through the waker, and `pump` applies the thumbnail event and raises
/// the revision.
#[test]
fn worker_event_wakes_and_pump_applies() {
    let directory = FacadeFixtures::temporary_directory("api_wake");
    FacadeFixtures::bracket(&directory, 3);
    let (waker, calls) = FacadeFixtures::counting_waker();
    let mut stacker = Stacker::new(waker);
    stacker.execute(Command::OpenFolder(directory)).unwrap();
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
            .any(|item| matches!(item.state, ItemState::Ready(_))),
        "the thumbnail event was applied"
    );
}

/// A refused command returns its `ApiError` and leaves the listing and the revision as the last
/// accepted command left them.
#[test]
fn refused_command_returns_error_and_changes_nothing() {
    let directory = FacadeFixtures::temporary_directory("api_refused");
    FacadeFixtures::bracket(&directory, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker
        .execute(Command::OpenFolder(directory.clone()))
        .unwrap();
    stacker
        .execute(Command::SelectItem {
            item: ItemId(1),
            mode: SelectMode::Single,
        })
        .unwrap();
    let revision = stacker.revision();

    let missing = directory.join("no-such-folder");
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
    assert_eq!(
        stacker.session.current_directory(),
        Some(directory.as_path())
    );
    assert_eq!(stacker.session.library().items().len(), 3);
    assert!(stacker.session.library().groups().is_empty());
    assert_eq!(
        stacker.revision(),
        revision + 1,
        "only ClearSelection counts"
    );
}

/// A command on a group that does not exist returns `UnknownGroup` and changes neither the groups
/// nor the revision.
#[test]
fn api_unknown_group_changes_nothing() {
    let directory = FacadeFixtures::temporary_directory("api_unknown_group");
    FacadeFixtures::bracket(&directory, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker.execute(Command::OpenFolder(directory)).unwrap();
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

/// The view-data types are owned, clone to an equal value, print, and compare by their fields.
#[test]
fn view_data_is_owned_clone_and_partial_equal() {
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
    FacadeFixtures::owned_clone_debug_equal(section);
    FacadeFixtures::owned_clone_debug_equal(action);
    FacadeFixtures::owned_clone_debug_equal(Thumbnail {
        width: 1,
        height: 1,
        rgba: Arc::from(vec![0u8; 4]),
    });
    FacadeFixtures::owned_clone_debug_equal(WizardBody::Frames(FramesView {
        introduction: "x".into(),
        groups: Vec::new(),
    }));
    FacadeFixtures::owned_clone_debug_equal(RunDetail::Failure { reason: "x".into() });
    FacadeFixtures::owned_clone_debug_equal(ParameterView::Segmented {
        key: ParameterKey::ActivityWindow,
        label: "Window".into(),
        options: vec![SegmentView {
            label: "3".into(),
            value: 3.0,
            selected: true,
        }],
        help: String::new(),
        modified: false,
    });
    FacadeFixtures::owned_clone_debug_equal(ChoiceGroupView {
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

/// The regroup and leave-during-batch questions are held until `Confirm` or `Dismiss` answers them,
/// and nothing happens before the answer (Browser AC 9, 14, 17).
#[test]
fn confirmation_held_until_confirm_or_dismiss() {
    // Regroup after a manual edit.
    let directory = FacadeFixtures::temporary_directory("api_confirm_regroup");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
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
    let directory = FacadeFixtures::temporary_directory("api_confirm_leave");
    let other = FacadeFixtures::temporary_directory("api_confirm_leave_other");
    FacadeFixtures::bracket(&other, 2);
    let mut stacker = FacadeFixtures::open_with_group(&directory);
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mutable().unwrap().advance().unwrap();
    stacker.session.start_processing().unwrap();
    assert!(stacker.session.batch_running());

    let Ok(Outcome::NeedsConfirmation(asked)) = stacker.execute(Command::OpenFolder(other.clone()))
    else {
        panic!("leaving during a batch must be confirmed first");
    };
    assert_eq!(asked.kind, ConfirmKind::LeaveDuringBatch);
    assert_eq!(stacker.confirmation(), Some(asked));
    assert_eq!(
        stacker.session.current_directory(),
        Some(directory.as_path())
    );

    assert_eq!(stacker.execute(Command::Dismiss), Ok(Outcome::Done));
    assert_eq!(stacker.confirmation(), None);
    assert_eq!(
        stacker.session.current_directory(),
        Some(directory.as_path())
    );
    assert!(
        stacker.session.batch_running(),
        "Keep stacking keeps the batch"
    );

    stacker.execute(Command::OpenFolder(other.clone())).unwrap();
    assert_eq!(stacker.execute(Command::Confirm), Ok(Outcome::Done));
    assert_eq!(stacker.confirmation(), None);
    assert_eq!(stacker.session.current_directory(), Some(other.as_path()));
    assert_eq!(stacker.session.library().items().len(), 2);
}

/// Revealing a group's output and opening the output folder return effects for the platform and
/// touch no disk.
#[test]
fn platform_actions_return_effects() {
    let directory = FacadeFixtures::temporary_directory("api_effects");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
    let output = directory.join("stacked").join("f0_stack.tif");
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
        Ok(Outcome::Effect(Effect::OpenPath(directory.join("stacked"))))
    );
    assert!(
        !directory.join("stacked").exists(),
        "the core touches no platform or disk"
    );
}

/// An unreadable folder sets an alert with the OS message and keeps the previous listing, and the
/// next successful navigation clears the alert.
#[test]
fn api_unreadable_folder_sets_alert() {
    let directory = FacadeFixtures::temporary_directory("api_alert");
    FacadeFixtures::bracket(&directory, 3);
    let mut stacker = Stacker::new(Arc::new(|| {}));
    stacker
        .execute(Command::OpenFolder(directory.clone()))
        .unwrap();
    assert_eq!(stacker.shell.alert, None);

    let result = stacker.execute(Command::OpenFolder(directory.join("nope")));
    assert!(matches!(result, Err(ApiError::FolderUnreadable(_))));
    let alert = stacker.shell.alert.clone().expect("an alert is set");
    assert_eq!(alert.title, "Couldn't open nope");
    assert!(
        alert.message.contains("No such file or directory"),
        "the OS message: {}",
        alert.message
    );
    // The previous listing stays.
    assert_eq!(
        stacker.session.current_directory(),
        Some(directory.as_path())
    );
    assert_eq!(stacker.session.library().items().len(), 3);

    // The next successful navigation clears it.
    stacker.execute(Command::OpenFolder(directory)).unwrap();
    assert_eq!(stacker.shell.alert, None);
}

/// `RevealOutput` returns the stacked file as an effect; a group without a file or one that does
/// not exist is refused and the revision stays.
#[test]
fn reveal_and_open_return_effects() {
    let directory = FacadeFixtures::temporary_directory("api_reveal");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
    let output = directory.join("stacked").join("f0_stack.tif");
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

/// `StopGrouping` is refused while no grouping runs and stops the grouping that runs.
#[test]
fn api_stop_grouping_command_reaches_the_session() {
    let directory = FacadeFixtures::temporary_directory("api_stop_grouping");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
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

/// The Focus stacking action shows once a group is checked and disappears when the batch starts and
/// unchecks its groups (U13, Browser AC 27).
#[test]
fn api_focus_stacking_hidden_during_batch() {
    let directory = FacadeFixtures::temporary_directory("api_hidden_stack");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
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
            count: 1,
            uncheck_label: "Uncheck all".into()
        })
    );
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mutable().unwrap().advance().unwrap();
    stacker.session.start_processing().unwrap();
    assert!(stacker.session.batch_running());
    // U13: starting the batch unchecks its groups, and the action is gone.
    assert!(!stacker.session.library().groups()[0].selected);
    assert!(stacker.session.library().selected_groups().is_empty());
    assert_eq!(stacker.browser().toolbar.stack_action, None);
}

/// A group with a stacked file shows the Stacked chip and the Show action until its members change
/// (U12).
#[test]
fn api_done_group_header_shows_stacked_and_show_file() {
    let directory = FacadeFixtures::temporary_directory("api_done_header");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
    assert_eq!(stacker.browser().sections[0].chip, None);
    let output = directory.join("stacked").join("f0_stack.tif");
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

/// A group in the batch shows its lock note, a disabled check and delete with the locked tooltip,
/// refuses drops and tile selection, and keeps the selection bar hidden.
#[test]
fn api_locked_group_tooltip_and_flags() {
    let directory = FacadeFixtures::temporary_directory("api_locked_flags");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    stacker.session.open_wizard().unwrap();
    stacker.session.wizard_mutable().unwrap().advance().unwrap();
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
    assert!(group.tiles.iter().all(|tile| !tile.interactive));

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

/// The minimized wizard shows the batch bar with the working group and the mean progress, and the
/// group chips read Stacked, Aligning and Queued, then Fusing (Browser AC 11, 13).
#[test]
fn api_batch_bar_and_locked_chips() {
    use crate::stack::batch::BatchEvent;
    let directory = FacadeFixtures::temporary_directory("api_batch_bar");
    let mut stacker = FacadeFixtures::started_batch_of_three(&directory);
    assert_eq!(stacker.batch_bar(), None, "the wizard is not minimized");
    stacker.shell.wizard_minimized = true;

    // Group 1 done, Group 2 aligning at 62%, Group 3 queued.
    let output = directory.join("stacked").join("f0_stack.tif");
    FacadeFixtures::run_event(
        &mut stacker,
        BatchEvent::State {
            group: GroupId(1),
            state: GroupRunState::Done {
                output: output.clone(),
            },
        },
    );
    stacker.session.unlock_group(GroupId(1)); // as `pump` does for a final group
    FacadeFixtures::run_event(
        &mut stacker,
        BatchEvent::State {
            group: GroupId(2),
            state: GroupRunState::Aligning,
        },
    );
    FacadeFixtures::run_event(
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
        bar.cancel.as_ref().map(|cancel| cancel.label.as_str()),
        Some("Cancel")
    );

    let chips: Vec<_> = stacker
        .browser()
        .sections
        .iter()
        .filter(|section| matches!(section.key, SectionKey::Group(_)))
        .map(|section| section.chip.clone().map(|chip| (chip.label, chip.tone)))
        .collect();
    assert_eq!(
        chips,
        [
            Some(("Stacked".to_owned(), Tone::Success)),
            Some(("Aligning".to_owned(), Tone::Accent)),
            Some(("Queued".to_owned(), Tone::Muted)),
        ]
    );

    FacadeFixtures::run_event(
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

/// After the batch ends the bar stays with the closing summary and nothing left to cancel, for
/// failed groups and for cancelled groups.
#[test]
fn api_minimized_batch_end_bar() {
    use crate::stack::batch::BatchEvent;
    let directory = FacadeFixtures::temporary_directory("api_batch_end_bar");
    let mut stacker = FacadeFixtures::started_batch_of_three(&directory);
    stacker.shell.wizard_minimized = true;
    let done = |number: u32| BatchEvent::State {
        group: GroupId(number),
        state: GroupRunState::Done {
            output: PathBuf::from(format!("stacked/g{number}_stack.tif")),
        },
    };
    FacadeFixtures::run_event(&mut stacker, done(1));
    FacadeFixtures::run_event(&mut stacker, done(2));
    FacadeFixtures::run_event(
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
    let directory = FacadeFixtures::temporary_directory("api_batch_end_bar_cancel");
    let mut stacker = FacadeFixtures::started_batch_of_three(&directory);
    stacker.shell.wizard_minimized = true;
    FacadeFixtures::run_event(&mut stacker, done(1));
    for number in [2, 3] {
        FacadeFixtures::run_event(
            &mut stacker,
            BatchEvent::State {
                group: GroupId(number),
                state: GroupRunState::Cancelled,
            },
        );
    }
    assert_eq!(
        stacker.batch_bar().unwrap().detail,
        "1 stacked · 2 cancelled"
    );
}

/// Regrouping after a manual edit asks with the spec's text, and its confirm button is the
/// destructive one.
#[test]
fn api_regroup_confirmation_copy() {
    let directory = FacadeFixtures::temporary_directory("api_regroup_copy");
    let mut stacker = FacadeFixtures::open_with_group(&directory);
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

/// Leaving a folder during a batch asks with the groups already saved and the groups that will be
/// cancelled, each with its phase (Browser AC 14).
#[test]
fn api_navigation_confirmation_copy() {
    use crate::stack::batch::BatchEvent;
    let directory = FacadeFixtures::temporary_directory("api_nav_copy");
    let mut stacker = FacadeFixtures::started_batch_of_three(&directory);
    let other = FacadeFixtures::temporary_directory("api_nav_copy_other");
    let state = |number: u32, state| BatchEvent::State {
        group: GroupId(number),
        state,
    };

    // Nothing saved yet: every group is cancelled.
    FacadeFixtures::run_event(&mut stacker, state(1, GroupRunState::Aligning));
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
    FacadeFixtures::run_event(
        &mut stacker,
        state(
            1,
            GroupRunState::Done {
                output: PathBuf::from("stacked/f0_stack.tif"),
            },
        ),
    );
    FacadeFixtures::run_event(&mut stacker, state(2, GroupRunState::Fusing));
    let Ok(Outcome::NeedsConfirmation(asked)) = stacker.execute(Command::OpenFolder(other)) else {
        panic!("leaving during a batch asks first");
    };
    assert_eq!(
        asked.body,
        "Opening another folder stops the batch. Group 1 is already saved. Group 2 (fusing) and Group 3 (queued) will be cancelled."
    );
    stacker.session.cancel_batch();
}

/// The Preferences view holds only a title and Close for now (AD-016).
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
