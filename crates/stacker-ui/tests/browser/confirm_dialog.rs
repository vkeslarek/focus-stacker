//! T55: the confirmation dialogs (SCRB-03, Browser AC 9, 10, 14, 15).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, ElementId, IntoElement, TestAppContext};
use stacker_core::api::{Command, ConfirmKind, GroupId, ItemId, Outcome, SectionKey};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::screens::ConfirmDialog;
use stacker_ui_fixtures::{
    CommandRecorder, Core, ProbeWindow, SyntheticFolder, TemporaryFolder, WidgetProbe,
};

/// The element ids of the confirm dialog.
struct ConfirmDialogIds;

impl ConfirmDialogIds {
    /// The id of the part `name` of the confirm dialog.
    fn at(name: &'static str) -> ElementId {
        ProbeWindow::at("confirm-dialog", name)
    }
}

/// The cores and dialogs of the confirmation tests.
struct ConfirmationDialogs;

impl ConfirmationDialogs {
    /// The number of groups the core lists.
    fn group_count(core: &Core) -> usize {
        core.0
            .borrow()
            .browser()
            .sections
            .iter()
            .filter(|section| matches!(section.key, SectionKey::Group(_)))
            .count()
    }

    /// Draws the core's pending confirmation, the way the shell does.
    fn open_dialog(cx: &mut TestAppContext, core: &Core) -> gpui_kit::AnyWindowHandle {
        let (dispatch, shown) = (core.dispatch(), core.clone());
        WidgetProbe::open(cx, 1280.0, 800.0, move |_, _| {
            match shown.0.borrow().confirmation() {
                Some(view) => ConfirmDialog::new(&view, dispatch.clone()).into_any_element(),
                None => gpui_kit::div().into_any_element(),
            }
        })
        .0
    }

    /// `groups` brackets of four 480 x 320 frames, one group each, and a folder
    /// `other` to leave for.
    fn start_batch(name: &str, groups: u32) -> (Core, std::path::PathBuf) {
        use stacker_core::testkit::files::TestFiles;
        let folder = TemporaryFolder::create(name);
        for group in 0..groups {
            for frame in 0..4 {
                let path = folder.join(format!("g{group}_{frame}.png"));
                TestFiles::write_scene(&path, 7, 480, 320).unwrap();
                TestFiles::set_modified_time(
                    &path,
                    1_000 * (i64::from(group) + 1) + i64::from(frame),
                )
                .unwrap();
            }
        }
        std::fs::create_dir_all(folder.join("other")).unwrap();
        let core = Core::open(&folder);
        core.settle_thumbnails();
        for group in 0..groups {
            core.group(group * 4, group * 4 + 3);
            core.run(Command::SetGroupChecked {
                group: GroupId(group + 1),
                checked: true,
            })
            .unwrap();
        }
        core.run(Command::OpenWizard).unwrap();
        core.run(Command::Next).unwrap();
        core.run(Command::StartStacking).unwrap();
        (core, folder)
    }

    /// Whether the wizard shows the batch stacking.
    fn is_stacking(core: &Core) -> bool {
        core.0.borrow().wizard().is_some_and(|wizard| {
            matches!(
                wizard.body,
                stacker_core::api::WizardBody::Processing(ref p) if p.heading.starts_with("Stacking")
            )
        })
    }

    /// The label of the current breadcrumb.
    fn current_crumb(core: &Core) -> String {
        let stacker = core.0.borrow();
        let crumbs = stacker.browser().toolbar.crumbs;
        crumbs
            .iter()
            .find(|crumb| crumb.current)
            .map(|crumb| crumb.label.clone())
            .expect("a current crumb")
    }
}

/// The dialogs show the copy the core gives and send the dismiss or confirm command.
#[gpui_kit::test]
fn dialogs_show_the_core_copy_and_send_dismiss_or_confirm(cx: &mut TestAppContext) {
    for artboard in [Artboard::Regroup, Artboard::NavConfirm] {
        let view = fixture(artboard).confirmation.expect("a confirmation");
        let (dispatch, log) = CommandRecorder::recording();
        let shown = view.clone();
        let (window, _) = WidgetProbe::open(cx, 1280.0, 800.0, move |_, _| {
            ConfirmDialog::new(&shown, dispatch.clone()).into_any_element()
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find(ConfirmDialogIds::at("cancel")).label(),
                Some(view.cancel_label.as_str())
            );
            assert_eq!(
                window.find(ConfirmDialogIds::at("confirm")).label(),
                Some(view.confirm_label.as_str())
            );
            window.click(ConfirmDialogIds::at("cancel"), cx);
            window.click(ConfirmDialogIds::at("confirm"), cx);
        })
        .unwrap();
        assert_eq!(*log.borrow(), vec![Command::Dismiss, Command::Confirm]);
    }
}

/// Regrouping over manual groups waits for the confirmation before it replaces them.
#[gpui_kit::test]
fn regroup_confirmation_dialog_gates_replace(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("confirm_regroup");
    SyntheticFolder::write_bracket(&folder, "a", 3, 1_000);
    let core = Core::open(&folder);
    core.settle_thumbnails();
    // A manual edit: only items 0 and 1 are grouped.
    core.group(0, 1);
    let manual = {
        let stacker = core.0.borrow();
        stacker
            .browser()
            .sections
            .iter()
            .find_map(|section| match section.key {
                SectionKey::Group(group) => Some(group),
                SectionKey::Ungrouped => None,
            })
            .expect("the manual group")
    };

    // Group Automatically asks first; Cancel keeps the groups.
    let Ok(Outcome::NeedsConfirmation(asked)) = core.run(Command::GroupAutomatically) else {
        panic!("regrouping after a manual edit asks first");
    };
    assert_eq!(asked.kind, ConfirmKind::Regroup);
    let window = ConfirmationDialogs::open_dialog(cx, &core);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find(ConfirmDialogIds::at("confirm")).is_some(),
            "the dialog is open"
        );
        window.click(ConfirmDialogIds::at("cancel"), cx);
    })
    .unwrap();
    assert!(core.0.borrow().confirmation().is_none());
    assert_eq!(core.group_members(manual.0), vec![ItemId(0), ItemId(1)]);
    assert!(!matches!(
        core.0.borrow().browser().toolbar.group_button,
        stacker_core::api::GroupButtonView::Running { .. }
    ));

    // Confirm replaces them: the three identical frames form one group.
    assert!(matches!(
        core.run(Command::GroupAutomatically),
        Ok(Outcome::NeedsConfirmation(_))
    ));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(ConfirmDialogIds::at("confirm"), cx);
    })
    .unwrap();
    core.settle("grouping", |stacker| {
        !matches!(
            stacker.browser().toolbar.group_button,
            stacker_core::api::GroupButtonView::Running { .. }
        ) && stacker.confirmation().is_none()
    });
    assert_eq!(ConfirmationDialogs::group_count(&core), 1);
    let all: Vec<_> = core
        .0
        .borrow()
        .browser()
        .sections
        .iter()
        .filter(|section| matches!(section.key, SectionKey::Group(_)))
        .flat_map(|section| section.tiles.iter().map(|tile| tile.item))
        .collect();
    assert_eq!(all, vec![ItemId(0), ItemId(1), ItemId(2)]);
}

/// Leaving the folder during a batch asks first: keeping leaves the batch alone, leaving cancels it.
#[gpui_kit::test]
fn navigation_confirm_keep_and_leave(cx: &mut TestAppContext) {
    let (core, folder) = ConfirmationDialogs::start_batch("confirm_nav", 6);
    let before = ConfirmationDialogs::current_crumb(&core);
    assert!(ConfirmationDialogs::is_stacking(&core));

    // "Keep stacking" leaves the folder and the batch alone.
    let Ok(Outcome::NeedsConfirmation(asked)) = core.run(Command::OpenFolder(folder.join("other")))
    else {
        panic!("leaving during a batch asks first");
    };
    assert_eq!(asked.kind, ConfirmKind::LeaveDuringBatch);
    let window = ConfirmationDialogs::open_dialog(cx, &core);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(ConfirmDialogIds::at("cancel")).label(),
            Some(asked.cancel_label.as_str())
        );
        assert_eq!(
            window.find(ConfirmDialogIds::at("confirm")).label(),
            Some(asked.confirm_label.as_str())
        );
        window.click(ConfirmDialogIds::at("cancel"), cx);
    })
    .unwrap();
    assert_eq!(ConfirmationDialogs::current_crumb(&core), before);
    assert!(ConfirmationDialogs::is_stacking(&core));
    assert!(core.0.borrow().confirmation().is_none());

    // "Cancel batch and leave" opens the folder and the batch ends.
    assert!(matches!(
        core.run(Command::OpenFolder(folder.join("other"))),
        Ok(Outcome::NeedsConfirmation(_))
    ));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(ConfirmDialogIds::at("confirm"), cx);
    })
    .unwrap();
    assert_eq!(ConfirmationDialogs::current_crumb(&core), "other");
    assert!(core.0.borrow().wizard().is_none());
    assert!(core.0.borrow().confirmation().is_none());
}
