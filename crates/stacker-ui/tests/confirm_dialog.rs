//! T55: the confirmation dialogs (SCRB-03, Browser AC 9, 10, 14, 15).
#![cfg(feature = "fixtures")]

mod common;
mod widget_support;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, ElementId, IntoElement, TestAppContext};
use stacker_core::api::{Command, ConfirmKind, GroupId, ItemId, Outcome, SectionKey};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::screens::ConfirmDialog;
use widget_support::{Core, open_probe, recorder};

fn at(name: &'static str) -> ElementId {
    (ElementId::from("confirm-dialog"), name).into()
}

fn members(core: &Core, group: u32) -> Vec<ItemId> {
    core.0
        .borrow()
        .browser()
        .sections
        .iter()
        .find(|s| s.key == SectionKey::Group(GroupId(group)))
        .map(|s| s.tiles.iter().map(|t| t.item).collect())
        .unwrap_or_default()
}

fn group_count(core: &Core) -> usize {
    core.0
        .borrow()
        .browser()
        .sections
        .iter()
        .filter(|s| matches!(s.key, SectionKey::Group(_)))
        .count()
}

/// Draws the core's pending confirmation, the way the shell does.
fn open_dialog(cx: &mut TestAppContext, core: &Core) -> gpui_kit::AnyWindowHandle {
    let (dispatch, shown) = (core.dispatch(), core.clone());
    open_probe(cx, 1280.0, 800.0, move |_, _| {
        match shown.0.borrow().confirmation() {
            Some(view) => ConfirmDialog::new(&view, dispatch.clone()).into_any_element(),
            None => gpui_kit::div().into_any_element(),
        }
    })
    .0
}

#[gpui_kit::test]
fn dialogs_show_the_core_copy_and_send_dismiss_or_confirm(cx: &mut TestAppContext) {
    for artboard in [Artboard::Regroup, Artboard::NavConfirm] {
        let view = fixture(artboard).confirmation.expect("a confirmation");
        let (dispatch, log) = recorder();
        let shown = view.clone();
        let (window, _) = open_probe(cx, 1280.0, 800.0, move |_, _| {
            ConfirmDialog::new(&shown, dispatch.clone()).into_any_element()
        });
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.find(at("cancel")).label(),
                Some(view.cancel_label.as_str())
            );
            assert_eq!(
                w.find(at("confirm")).label(),
                Some(view.confirm_label.as_str())
            );
            w.click(at("cancel"), cx);
            w.click(at("confirm"), cx);
        })
        .unwrap();
        assert_eq!(*log.borrow(), vec![Command::Dismiss, Command::Confirm]);
    }
}

#[gpui_kit::test]
fn regroup_confirmation_dialog_gates_replace(cx: &mut TestAppContext) {
    let dir = common::temp_dir("confirm_regroup");
    common::bracket(&dir, "a", 3, 1_000);
    let core = Core::open(&dir);
    core.settle_thumbnails();
    // A manual edit: only items 0 and 1 are grouped.
    core.group(0, 1);
    let manual = {
        let stacker = core.0.borrow();
        stacker
            .browser()
            .sections
            .iter()
            .find_map(|s| match s.key {
                SectionKey::Group(g) => Some(g),
                SectionKey::Ungrouped => None,
            })
            .expect("the manual group")
    };

    // Group Automatically asks first; Cancel keeps the groups.
    let Ok(Outcome::NeedsConfirmation(asked)) = core.run(Command::GroupAutomatically) else {
        panic!("regrouping after a manual edit asks first");
    };
    assert_eq!(asked.kind, ConfirmKind::Regroup);
    let window = open_dialog(cx, &core);
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find(at("confirm")).is_some(), "the dialog is open");
        w.click(at("cancel"), cx);
    })
    .unwrap();
    assert!(core.0.borrow().confirmation().is_none());
    assert_eq!(members(&core, manual.0), vec![ItemId(0), ItemId(1)]);
    assert!(!matches!(
        core.0.borrow().browser().toolbar.group_button,
        stacker_core::api::GroupButtonView::Running { .. }
    ));

    // Confirm replaces them: the three identical frames form one group.
    assert!(matches!(
        core.run(Command::GroupAutomatically),
        Ok(Outcome::NeedsConfirmation(_))
    ));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(at("confirm"), cx);
    })
    .unwrap();
    core.settle("grouping", |s| {
        !matches!(
            s.browser().toolbar.group_button,
            stacker_core::api::GroupButtonView::Running { .. }
        ) && s.confirmation().is_none()
    });
    assert_eq!(group_count(&core), 1);
    let all: Vec<_> = core
        .0
        .borrow()
        .browser()
        .sections
        .iter()
        .filter(|s| matches!(s.key, SectionKey::Group(_)))
        .flat_map(|s| s.tiles.iter().map(|t| t.item))
        .collect();
    assert_eq!(all, vec![ItemId(0), ItemId(1), ItemId(2)]);
}

/// `groups` brackets of four 480 x 320 frames, one group each, and a folder
/// `other` to leave for.
fn batch_core(name: &str, groups: u32) -> (Core, std::path::PathBuf) {
    use stacker_core::testkit::{files, scene};
    let dir = common::temp_dir(name);
    let frame = scene::render(
        &scene::Scene::new(7),
        stacker_core::image::Size {
            width: 480,
            height: 320,
        },
        &stacker_core::align::model::Transform::identity(),
    );
    for g in 0..groups {
        for i in 0..4 {
            let path = dir.join(format!("g{g}_{i}.png"));
            files::write_image(&path, &frame).unwrap();
            files::set_mtime(&path, 1_000 * (i64::from(g) + 1) + i64::from(i)).unwrap();
        }
    }
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let core = Core::open(&dir);
    core.settle_thumbnails();
    for g in 0..groups {
        core.group(g * 4, g * 4 + 3);
        core.run(Command::SetGroupChecked {
            group: GroupId(g + 1),
            checked: true,
        })
        .unwrap();
    }
    core.run(Command::OpenWizard).unwrap();
    core.run(Command::Next).unwrap();
    core.run(Command::StartStacking).unwrap();
    (core, dir)
}

fn processing(core: &Core) -> bool {
    core.0.borrow().wizard().is_some_and(|w| {
        matches!(
            w.body,
            stacker_core::api::WizardBody::Processing(ref p) if p.heading.starts_with("Stacking")
        )
    })
}

fn current_crumb(core: &Core) -> String {
    let stacker = core.0.borrow();
    let crumbs = stacker.browser().toolbar.crumbs;
    crumbs
        .iter()
        .find(|c| c.current)
        .map(|c| c.label.clone())
        .expect("a current crumb")
}

#[gpui_kit::test]
fn nav_confirm_keep_and_leave(cx: &mut TestAppContext) {
    let (core, dir) = batch_core("confirm_nav", 6);
    let before = current_crumb(&core);
    assert!(processing(&core));

    // "Keep stacking" leaves the folder and the batch alone.
    let Ok(Outcome::NeedsConfirmation(asked)) = core.run(Command::OpenFolder(dir.join("other")))
    else {
        panic!("leaving during a batch asks first");
    };
    assert_eq!(asked.kind, ConfirmKind::LeaveDuringBatch);
    let window = open_dialog(cx, &core);
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(at("cancel")).label(),
            Some(asked.cancel_label.as_str())
        );
        assert_eq!(
            w.find(at("confirm")).label(),
            Some(asked.confirm_label.as_str())
        );
        w.click(at("cancel"), cx);
    })
    .unwrap();
    assert_eq!(current_crumb(&core), before);
    assert!(processing(&core));
    assert!(core.0.borrow().confirmation().is_none());

    // "Cancel batch and leave" opens the folder and the batch ends.
    assert!(matches!(
        core.run(Command::OpenFolder(dir.join("other"))),
        Ok(Outcome::NeedsConfirmation(_))
    ));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(at("confirm"), cx);
    })
    .unwrap();
    assert_eq!(current_crumb(&core), "other");
    assert!(core.0.borrow().wizard().is_none());
    assert!(core.0.borrow().confirmation().is_none());
}
