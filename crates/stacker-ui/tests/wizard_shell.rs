//! T63: the wizard dialog shell (SCRW-01, Wizard AC 1, 13, 19, 20; STK-01).
//! Ported from the old shell tests: same names, now through `AppShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::api::{Command, FooterAction, HeaderAction, WizardStep};
use stacker_ui_fixtures::{OutputFiles, ShellHarness, WizardHarness};

#[gpui_kit::test]
async fn focus_stacking_opens_wizard_for_selected_groups(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_open", 3, 2);
    // Groups 0 and 2 selected, group 1 not.
    WizardHarness::open(cx, window, &shell, &[ids[0], ids[2]]);
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-dialog").is_some(), "the dialog is open");
    });
    let browser = ShellHarness::browser_view(cx, &shell);
    let title_of = |g| {
        browser
            .sections
            .iter()
            .find(|s| s.key == stacker_core::api::SectionKey::Group(g))
            .unwrap()
            .title
            .clone()
    };
    ShellHarness::with_window(cx, window, |w, _| {
        for id in [ids[0], ids[2]] {
            assert_eq!(
                w.find(("frames-title", id.0)).label(),
                Some(title_of(id).as_str())
            );
        }
        assert!(w.try_find(("frames-card", ids[1].0)).is_none());
    });
    let listed: Vec<_> = match WizardHarness::view(cx, &shell)
        .expect("the core opened the wizard")
        .body
    {
        stacker_core::api::WizardBody::Frames(f) => f.groups.iter().map(|g| g.group).collect(),
        _ => panic!("the Frames step"),
    };
    assert_eq!(listed, vec![ids[0], ids[2]]);
}

#[gpui_kit::test]
async fn wizard_stepper_highlights_current_step(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_stepper", 1, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);

    // Order and labels, and the selected one follows the core's step.
    let check = |cx: &mut TestAppContext| {
        let view = WizardHarness::view(cx, &shell).unwrap();
        ShellHarness::with_window(cx, window, |w, _| {
            for (n, s) in view.steps.iter().enumerate() {
                let item = w.find(WizardHarness::step_id(n));
                assert_eq!(item.label(), Some(s.label.as_str()));
                assert_eq!(
                    item.selected(),
                    Some(n == view.step as usize),
                    "step {}",
                    s.label
                );
            }
            let labels: Vec<_> = (0..3)
                .map(|n| w.find(WizardHarness::step_id(n)).label().map(str::to_owned))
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

    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    assert_eq!(check(cx), WizardStep::Method);

    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    assert_eq!(check(cx), WizardStep::Frames);
}

#[gpui_kit::test]
async fn closing_wizard_before_processing_leaves_no_output(cx: &mut TestAppContext) {
    let (window, shell, dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_close", 2, 2);
    let files_before = OutputFiles::names(&dir);
    let members_before: Vec<_> = {
        let view = ShellHarness::browser_view(cx, &shell);
        ids.iter()
            .map(|&g| ShellHarness::members(&view, g))
            .collect()
    };
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));

    // Close from the Method step.
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-header-close", cx));
    ShellHarness::settle(cx, "dialog closed", |cx| {
        !WizardHarness::is_open(cx, window)
    });

    assert!(WizardHarness::view(cx, &shell).is_none());
    assert_eq!(
        OutputFiles::names(&dir),
        files_before,
        "nothing was written"
    );
    let view = ShellHarness::browser_view(cx, &shell);
    let after: Vec<_> = ids
        .iter()
        .map(|&g| ShellHarness::members(&view, g))
        .collect();
    assert_eq!(after, members_before);
    assert!(
        view.sections.iter().all(|s| s.lock_note.is_none()),
        "the groups stay editable"
    );
}

#[gpui_kit::test]
async fn wizard_modal_shell_header_stepper_footer(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_parts", 1, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    let view = WizardHarness::view(cx, &shell).unwrap();
    ShellHarness::with_window(cx, window, |w, _| {
        // Header: title, subtitle, stepper and Close.
        assert_eq!(w.find("wizard-title").label(), Some(view.title.as_str()));
        assert_eq!(
            w.find("wizard-subtitle").label(),
            Some(view.subtitle.as_str())
        );
        assert!(w.try_find(WizardHarness::step_id(0)).is_some());
        assert!(matches!(view.header_action, HeaderAction::Close(_)));
        assert!(w.try_find("wizard-header-close").is_some());
        // Footer: the buttons the core lists, in its labels.
        for b in &view.footer.buttons {
            let id = match b.action {
                FooterAction::Next => "wizard-next",
                other => panic!("unexpected footer button {other:?}"),
            };
            assert_eq!(w.find(id).label(), Some(b.label.as_str()));
            assert_eq!(w.find(id).disabled() == Some(true), !b.enabled);
        }
        // The dialog fits the 1024 x 700 window.
        let b = w.find("wizard-dialog").bounds();
        assert!(b.size.width <= w.viewport_size().width);
        assert!(b.size.height <= w.viewport_size().height);
    });
    // The Method step offers Back and Start stacking.
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(w.find("wizard-start").label(), Some("Start stacking"));
        assert_eq!(w.find("wizard-back").label(), Some("Back"));
        assert!(w.try_find("wizard-next").is_none());
    });
}

#[gpui_kit::test]
async fn minimize_hides_wizard_and_shows_batch_bar(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) =
        ShellHarness::with_big_groups(cx, "wiz_shell_minimize", 6, None);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(
            w.try_find("batch-bar").is_none(),
            "no bar while the wizard shows"
        );
        assert!(w.try_find("wizard-header-minimize").is_some());
    });

    // Minimize hides the dialog and the strip appears; its Show brings it back.
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-minimize", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(
            w.try_find("wizard-dialog").is_none(),
            "the dialog is hidden"
        );
        assert!(w.try_find("batch-bar").is_some(), "the batch bar shows");
    });
    ShellHarness::with_window(cx, window, |w, cx| w.click("batch-show", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-dialog").is_some());
        assert!(w.try_find("batch-bar").is_none());
    });

    // The header button minimizes too.
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-header-minimize", cx));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-dialog").is_none());
    });
    let _ = ShellHarness::command(cx, &shell, Command::CancelBatch);
    ShellHarness::settle(cx, "batch", |cx| {
        WizardHarness::view(cx, &shell).is_none() || WizardHarness::batch_finished(cx, &shell)
    });
}

#[gpui_kit::test]
async fn wizard_close_before_processing_and_after_end(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_shell_close_ends", 1, 3);
    // Before processing: the header Close ends the wizard and is on every step.
    WizardHarness::open(cx, window, &shell, &ids);
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-header-close", cx));
    ShellHarness::settle(cx, "closed", |cx| !WizardHarness::is_open(cx, window));
    assert!(WizardHarness::view(cx, &shell).is_none());

    // After the end: Close in the footer ends it, while the batch runs it is absent.
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-start", cx));
    if !WizardHarness::batch_finished(cx, &shell) {
        ShellHarness::with_window(cx, window, |w, _| {
            assert!(w.try_find("wizard-close").is_none(), "batch still running");
            assert!(w.try_find("wizard-cancel").is_some());
        });
    }
    ShellHarness::settle(cx, "batch", |cx| WizardHarness::batch_finished(cx, &shell));
    ShellHarness::with_window(cx, window, |w, _| {
        assert!(w.try_find("wizard-close").is_some());
        assert!(w.try_find("wizard-cancel").is_none());
        assert_eq!(
            w.find("wizard-open-output").label(),
            Some("Open output folder")
        );
    });
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-close", cx));
    ShellHarness::settle(cx, "closed", |cx| !WizardHarness::is_open(cx, window));
    assert!(WizardHarness::view(cx, &shell).is_none());
}
