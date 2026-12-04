//! T67: the wizard dialog shell (WIZ-01 AC 1, AC 8; STK-01).

mod common;

use common::{all_frames_on, analysed, host_with_groups, open_wizard, settle, with_window};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::wizard::Step;

#[gpui_kit::test]
async fn focus_stacking_opens_wizard_for_selected_groups(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_shell_open", 3, 2);
    // Groups 0 and 2 selected, group 1 not.
    open_wizard(cx, window, &bridge, &[ids[0], ids[2]]);

    let name_of = |cx: &mut TestAppContext, id| {
        bridge.read_with(cx, |b, _| b.library().group(id).unwrap().name.clone())
    };
    let names = [name_of(cx, ids[0]), name_of(cx, ids[2])];
    with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-dialog").is_some(), "the dialog is open");
        for (id, name) in [(ids[0], &names[0]), (ids[2], &names[1])] {
            assert_eq!(w.find(("wizard-group", id.0)).label(), Some(name.as_str()));
        }
        assert!(w.try_find(("wizard-group", ids[1].0)).is_none());
    });
    let listed: Vec<_> = bridge.read_with(cx, |b, _| {
        b.session()
            .wizard()
            .expect("the core opened the wizard")
            .groups()
            .iter()
            .map(|g| g.id)
            .collect()
    });
    assert_eq!(listed, vec![ids[0], ids[2]]);
}

#[gpui_kit::test]
async fn wizard_stepper_highlights_current_step(cx: &mut TestAppContext) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, "wiz_shell_stepper", 1, 3);
    open_wizard(cx, window, &bridge, &ids);
    settle(cx, "analysis", |cx| analysed(cx, &bridge));
    all_frames_on(cx, &bridge);

    // Order and labels, and the selected one follows the core's step.
    let check = |cx: &mut TestAppContext| {
        let step = bridge.read_with(cx, |b, _| b.session().wizard().unwrap().step());
        with_window(cx, window, |w, _| {
            for (n, s) in Step::ALL.iter().enumerate() {
                let item = w.find(("wizard-step", n as u32));
                assert_eq!(item.label(), Some(s.title()));
                assert_eq!(item.selected(), Some(*s == step), "step {}", s.title());
            }
            let labels: Vec<_> = (0..3u32)
                .map(|n| w.find(("wizard-step", n)).label().map(str::to_owned))
                .collect();
            assert_eq!(
                labels,
                [
                    Some("Frames".into()),
                    Some("Method".into()),
                    Some("Processing".into())
                ]
            );
        });
        step
    };
    assert_eq!(check(cx), Step::Frames);

    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    assert_eq!(check(cx), Step::Method);

    with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    assert_eq!(check(cx), Step::Frames);
}

#[gpui_kit::test]
async fn closing_wizard_before_processing_leaves_no_output(cx: &mut TestAppContext) {
    let (window, bridge, dir, ids) = host_with_groups(cx, "wiz_shell_close", 2, 2);
    let files_before = file_names(&dir);
    let members_before: Vec<_> = ids
        .iter()
        .map(|&g| common::members(cx, &bridge, g))
        .collect();
    open_wizard(cx, window, &bridge, &ids);
    settle(cx, "analysis", |cx| analysed(cx, &bridge));
    all_frames_on(cx, &bridge);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));

    // Close from the Method step.
    with_window(cx, window, |w, cx| w.click("wizard-cancel", cx));
    settle(cx, "dialog closed", |cx| {
        with_window(cx, window, |w, _| w.try_find("wizard-dialog").is_none())
    });

    assert!(bridge.read_with(cx, |b, _| b.session().wizard().is_none()));
    assert_eq!(file_names(&dir), files_before, "nothing was written");
    assert_eq!(group_members(cx, &bridge, &ids), members_before);
    assert!(
        bridge.read_with(cx, |b, _| b.library().groups().iter().all(|g| !g.locked)),
        "the groups stay editable"
    );
}

fn file_names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn group_members(
    cx: &mut TestAppContext,
    bridge: &gpui_kit::Entity<stacker_ui::bridge::CoreBridge>,
    ids: &[stacker_core::library::GroupId],
) -> Vec<Vec<stacker_core::library::ItemId>> {
    ids.iter()
        .map(|&g| common::members(cx, bridge, g))
        .collect()
}
