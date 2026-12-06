//! T63: the wizard dialog shell (SCRW-01, Wizard AC 1, 13, 19, 20; STK-01).
//! Ported from the old shell tests: same names, now through `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::api::{Command, FooterAction, HeaderAction, WizardStep};
use stacker_ui_fixtures::{OutputFiles, ShellHarness, WizardHarness};

/// The Focus stacking button opens the wizard for the checked groups.
#[gpui_kit::test]
async fn focus_stacking_opens_wizard_for_selected_groups(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_open", 3, 2);
    // Groups 0 and 2 selected, group 1 not.
    WizardHarness::open(cx, window, &shell, &[ids[0], ids[2]]);
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(
            window.try_find("wizard-dialog").is_some(),
            "the dialog is open"
        );
    });
    let browser = ShellHarness::browser_view(cx, &shell);
    let title_of = |group| {
        browser
            .sections
            .iter()
            .find(|section| section.key == stacker_core::api::SectionKey::Group(group))
            .unwrap()
            .title
            .clone()
    };
    ShellHarness::with_window(cx, window, |window, _| {
        for id in [ids[0], ids[2]] {
            assert_eq!(
                window.find(("frames-title", id.0)).label(),
                Some(title_of(id).as_str())
            );
        }
        assert!(window.try_find(("frames-card", ids[1].0)).is_none());
    });
    let listed: Vec<_> = match WizardHarness::view(cx, &shell)
        .expect("the core opened the wizard")
        .body
    {
        stacker_core::api::WizardBody::Frames(frames) => {
            frames.groups.iter().map(|group| group.group).collect()
        }
        _ => panic!("the Frames step"),
    };
    assert_eq!(listed, vec![ids[0], ids[2]]);
}

/// The stepper lists the steps in order and highlights the current one.
#[gpui_kit::test]
async fn wizard_stepper_highlights_current_step(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_stepper", 1, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);

    // Order and labels, and the selected one follows the core's step.
    let check = |cx: &mut TestAppContext| {
        let view = WizardHarness::view(cx, &shell).unwrap();
        ShellHarness::with_window(cx, window, |window, _| {
            for (position, step) in view.steps.iter().enumerate() {
                let item = window.find(WizardHarness::step_id(position));
                assert_eq!(item.label(), Some(step.label.as_str()));
                assert_eq!(
                    item.selected(),
                    Some(position == view.step as usize),
                    "step {}",
                    step.label
                );
            }
            let labels: Vec<_> = (0..3)
                .map(|position| {
                    window
                        .find(WizardHarness::step_id(position))
                        .label()
                        .map(str::to_owned)
                })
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
        view.step
    };
    assert_eq!(check(cx), WizardStep::Frames);

    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    assert_eq!(check(cx), WizardStep::Method);

    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-back", cx));
    assert_eq!(check(cx), WizardStep::Frames);
}

/// Closing the wizard before processing leaves no output and unlocks the groups.
#[gpui_kit::test]
async fn closing_wizard_before_processing_leaves_no_output(cx: &mut TestAppContext) {
    let (window, shell, folder, ids) = ShellHarness::with_groups(cx, "wiz_shell_close", 2, 2);
    let files_before = OutputFiles::names(&folder);
    let members_before: Vec<_> = {
        let view = ShellHarness::browser_view(cx, &shell);
        ids.iter()
            .map(|&group| ShellHarness::members(&view, group))
            .collect()
    };
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));

    // Close from the Method step.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("wizard-header-close", cx)
    });
    ShellHarness::settle(cx, "dialog closed", |cx| {
        !WizardHarness::is_open(cx, window)
    });

    assert!(WizardHarness::view(cx, &shell).is_none());
    assert_eq!(
        OutputFiles::names(&folder),
        files_before,
        "nothing was written"
    );
    let view = ShellHarness::browser_view(cx, &shell);
    let after: Vec<_> = ids
        .iter()
        .map(|&group| ShellHarness::members(&view, group))
        .collect();
    assert_eq!(after, members_before);
    assert!(
        view.sections
            .iter()
            .all(|section| section.lock_note.is_none()),
        "the groups stay editable"
    );
}

/// The wizard modal shows its header, its stepper and its footer buttons inside the window.
#[gpui_kit::test]
async fn wizard_modal_shell_header_stepper_footer(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_parts", 1, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    let view = WizardHarness::view(cx, &shell).unwrap();
    ShellHarness::with_window(cx, window, |window, _| {
        // Header: title, subtitle, stepper and Close.
        assert_eq!(
            window.find("wizard-title").label(),
            Some(view.title.as_str())
        );
        assert_eq!(
            window.find("wizard-subtitle").label(),
            Some(view.subtitle.as_str())
        );
        assert!(window.try_find(WizardHarness::step_id(0)).is_some());
        assert!(matches!(view.header_action, HeaderAction::Close(_)));
        assert!(window.try_find("wizard-header-close").is_some());
        // Footer: the buttons the core lists, in its labels.
        for button in &view.footer.buttons {
            let id = match button.action {
                FooterAction::Next => "wizard-next",
                other => panic!("unexpected footer button {other:?}"),
            };
            assert_eq!(window.find(id).label(), Some(button.label.as_str()));
            assert_eq!(window.find(id).disabled() == Some(true), !button.enabled);
        }
        // The dialog fits the 1024 x 700 window.
        let dialog_bounds = window.find("wizard-dialog").bounds();
        assert!(dialog_bounds.size.width <= window.viewport_size().width);
        assert!(dialog_bounds.size.height <= window.viewport_size().height);
    });
    // The Method step offers Back and Start stacking.
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(window.find("wizard-start").label(), Some("Start stacking"));
        assert_eq!(window.find("wizard-back").label(), Some("Back"));
        assert!(window.try_find("wizard-next").is_none());
    });
}

/// Minimizing the wizard hides it and shows the batch bar.
#[gpui_kit::test]
async fn minimize_hides_wizard_and_shows_batch_bar(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) =
        ShellHarness::with_big_groups(cx, "wiz_shell_minimize", 6, None);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(
            window.try_find("batch-bar").is_none(),
            "no bar while the wizard shows"
        );
        assert!(window.try_find("wizard-header-minimize").is_some());
    });

    // Minimize hides the dialog and the strip appears; its Show brings it back.
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-minimize", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(
            window.try_find("wizard-dialog").is_none(),
            "the dialog is hidden"
        );
        assert!(
            window.try_find("batch-bar").is_some(),
            "the batch bar shows"
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("batch-show", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("wizard-dialog").is_some());
        assert!(window.try_find("batch-bar").is_none());
    });

    // The header button minimizes too.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("wizard-header-minimize", cx)
    });
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("wizard-dialog").is_none());
    });
    let _ = ShellHarness::command(cx, &shell, Command::CancelBatch);
    ShellHarness::settle(cx, "batch", |cx| {
        WizardHarness::view(cx, &shell).is_none() || WizardHarness::batch_finished(cx, &shell)
    });
}

/// The wizard closes before processing starts and after the batch ends.
#[gpui_kit::test]
async fn wizard_close_before_processing_and_after_end(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_close_ends", 1, 3);
    // Before processing: the header Close ends the wizard and is on every step.
    WizardHarness::open(cx, window, &shell, &ids);
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("wizard-header-close", cx)
    });
    ShellHarness::settle(cx, "closed", |cx| !WizardHarness::is_open(cx, window));
    assert!(WizardHarness::view(cx, &shell).is_none());

    // After the end: Close in the footer ends it, while the batch runs it is absent.
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));
    if !WizardHarness::batch_finished(cx, &shell) {
        ShellHarness::with_window(cx, window, |window, _| {
            assert!(
                window.try_find("wizard-close").is_none(),
                "batch still running"
            );
            assert!(window.try_find("wizard-cancel").is_some());
        });
    }
    ShellHarness::settle(cx, "batch", |cx| WizardHarness::batch_finished(cx, &shell));
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("wizard-close").is_some());
        assert!(window.try_find("wizard-cancel").is_none());
        assert_eq!(
            window.find("wizard-open-output").label(),
            Some("Open output folder")
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-close", cx));
    ShellHarness::settle(cx, "closed", |cx| !WizardHarness::is_open(cx, window));
    assert!(WizardHarness::view(cx, &shell).is_none());
}
