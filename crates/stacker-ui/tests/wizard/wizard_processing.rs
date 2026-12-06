//! T63: the Processing step on small synthetic stacks (SCRW-03, Wizard AC
//! 11-18; STK-01). Ported: same names, now through `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use stacker_core::api::{GroupId, RunDetail, RunRowView};
use stacker_ui::application::ApplicationShell;
use stacker_ui_fixtures::{OutputFiles, ProbeWindow, ShellHarness, TemporaryFolder, WizardHarness};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Reads and drives the Processing step of the wizard in a shell.
struct ProcessingWizard;

impl ProcessingWizard {
    /// `groups` brackets of four 480 x 320 frames, the wizard open on all of them
    /// and on the Method step.
    fn setup(
        cx: &mut TestAppContext,
        name: &str,
        groups: usize,
        corrupt: Option<usize>,
    ) -> (
        AnyWindowHandle,
        Entity<ApplicationShell>,
        PathBuf,
        Vec<GroupId>,
    ) {
        let (window, shell, folder, ids) = ShellHarness::with_big_groups(cx, name, groups, corrupt);
        WizardHarness::open(cx, window, &shell, &ids);
        WizardHarness::switch_all_frames_on(cx, &shell);
        ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
        (window, shell, folder, ids)
    }

    /// The run rows of the Processing step, or none when the wizard is not there.
    fn rows(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> Vec<RunRowView> {
        WizardHarness::processing_view(cx, shell)
            .map(|processing| processing.rows)
            .unwrap_or_default()
    }

    /// The label of the status chip of the run of `group`.
    fn chip(cx: &mut TestAppContext, window: AnyWindowHandle, group: GroupId) -> String {
        ShellHarness::with_window(cx, window, |window, _| {
            window
                .find(ProbeWindow::at_element(("run", group.0), "status"))
                .label()
                .unwrap()
                .to_owned()
        })
    }

    /// Six small frames with frame 3 showing another scene, written as
    /// TIFFs; one library group, the wizard open on the Method step.
    fn outlier_setup(
        cx: &mut TestAppContext,
        name: &str,
    ) -> (AnyWindowHandle, Entity<ApplicationShell>, PathBuf, GroupId) {
        let folder = TemporaryFolder::create(name);
        stacker_core::testkit::synthetic::SyntheticStack::drifting_with_foreign_frame()
            .write_as_numbered_tiffs(&folder)
            .unwrap();
        let (window, shell) = ShellHarness::open(cx, &folder);
        ShellHarness::settle(cx, "thumbnails", |cx| {
            ShellHarness::thumbnails_ready(cx, &shell)
        });
        ShellHarness::group_items(cx, &shell, 0, 5);
        let ids = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell));
        WizardHarness::open(cx, window, &shell, &ids);
        ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
        (window, shell, folder, ids[0])
    }
}

/// The Processing step lists the state and progress of each group while the batch runs.
#[gpui_kit::test]
async fn processing_step_lists_group_states_and_progress(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ProcessingWizard::setup(cx, "wiz_proc_states", 2, None);
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));

    let mut seen: Vec<BTreeSet<String>> = vec![BTreeSet::new(); ids.len()];
    let mut progress_seen = false;
    let record =
        |cx: &mut TestAppContext, seen: &mut Vec<BTreeSet<String>>, progress: &mut bool| {
            ShellHarness::with_window(cx, window, |window, _| {
                for (set, group) in seen.iter_mut().zip(&ids) {
                    // Every row carries the group's name and its state.
                    assert!(
                        window
                            .try_find(ProbeWindow::at_element(("run", group.0), "title"))
                            .is_some()
                    );
                    set.insert(
                        window
                            .find(ProbeWindow::at_element(("run", group.0), "status"))
                            .label()
                            .unwrap()
                            .to_owned(),
                    );
                    *progress |= window
                        .try_find(ProbeWindow::at_element(("run-progress", group.0), "label"))
                        .is_some();
                }
            });
        };
    // Right after Start every group is queued: the core has not reported yet.
    record(cx, &mut seen, &mut progress_seen);
    for set in &seen {
        assert_eq!(set.iter().collect::<Vec<_>>(), ["Queued"]);
    }
    ShellHarness::settle(cx, "batch", |cx| {
        record(cx, &mut seen, &mut progress_seen);
        WizardHarness::batch_finished(cx, &shell)
    });
    record(cx, &mut seen, &mut progress_seen);

    assert!(progress_seen, "a running group shows its progress bar");
    for (set, group) in seen.iter().zip(&ids) {
        assert!(set.contains("Queued"), "{group:?} was queued: {set:?}");
        assert!(
            set.contains("Aligning") || set.contains("Fusing"),
            "{group:?} was aligning or fusing: {set:?}"
        );
        assert!(set.contains("Done"), "{group:?} ended done: {set:?}");
    }
    ShellHarness::with_window(cx, window, |window, _| {
        for group in &ids {
            assert!(
                window
                    .try_find(ProbeWindow::at_element(("run-progress", group.0), "label"))
                    .is_none()
            );
        }
    });
}

/// When the batch ends, the Processing step shows the final states and the left-out frames, and offers Close.
#[gpui_kit::test]
async fn processing_step_shows_final_states_outliers_and_close(cx: &mut TestAppContext) {
    let (window, shell, folder, ids) = ProcessingWizard::setup(cx, "wiz_proc_final", 8, Some(1));
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(
            window.try_find("wizard-close").is_none(),
            "batch not finished"
        );
    });

    // Cancel once the failing group has been reported.
    ShellHarness::settle(cx, "second group final", |cx| {
        matches!(
            ProcessingWizard::rows(cx, &shell)[1].detail,
            RunDetail::Failure { .. } | RunDetail::Output { .. }
        )
    });
    if !WizardHarness::batch_finished(cx, &shell) {
        ShellHarness::with_window(cx, window, |window, _| {
            assert!(
                window.try_find("wizard-close").is_none(),
                "batch still running"
            );
        });
        ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-cancel", cx));
    }
    ShellHarness::settle(cx, "batch", |cx| WizardHarness::batch_finished(cx, &shell));

    let runs = ProcessingWizard::rows(cx, &shell);
    // A done group shows its output path, a failed one its reason, a
    // cancelled one `Cancelled`.
    let RunDetail::Output { path_text } = &runs[0].detail else {
        panic!("first group is done: {:?}", runs[0].detail);
    };
    assert!(
        folder.join(path_text).exists(),
        "the done group's output file exists: {path_text}"
    );
    let RunDetail::Failure { reason } = &runs[1].detail else {
        panic!("second group failed: {:?}", runs[1].detail);
    };
    assert!(!reason.is_empty());
    assert_eq!(runs[7].chip.label, "Cancelled");

    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window.find(("run-output", ids[0].0)).label(),
            Some(path_text.as_str())
        );
        assert_eq!(
            window.find(("run-failure", ids[1].0)).label(),
            Some(reason.as_str())
        );
    });
    assert_eq!(ProcessingWizard::chip(cx, window, ids[0]), "Done");
    assert_eq!(ProcessingWizard::chip(cx, window, ids[1]), "Failed");
    assert_eq!(ProcessingWizard::chip(cx, window, ids[7]), "Cancelled");

    // Neither a clean, a failed nor a cancelled group lists outliers.
    ShellHarness::with_window(cx, window, |window, _| {
        for group in [ids[0], ids[1], ids[7]] {
            assert!(window.try_find(("left-out", group.0)).is_none());
        }
    });

    // Close appears only now and closes the wizard.
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("wizard-close").is_some());
        assert!(window.try_find("wizard-cancel").is_none());
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-close", cx));
    ShellHarness::settle(cx, "dialog closed", |cx| {
        !WizardHarness::is_open(cx, window)
    });
    assert!(WizardHarness::view(cx, &shell).is_none());
}

/// Cancel stops the batch: some group shows Cancelled, no partial file is left and the wizard can be closed.
#[gpui_kit::test]
async fn cancel_button_cancels_batch(cx: &mut TestAppContext) {
    let (window, shell, folder, _ids) = ProcessingWizard::setup(cx, "wiz_proc_cancel", 6, None);
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-cancel", cx));
    ShellHarness::settle(cx, "batch", |cx| WizardHarness::batch_finished(cx, &shell));

    let runs = ProcessingWizard::rows(cx, &shell);
    assert!(
        runs.iter().any(|run| run.chip.label == "Cancelled"),
        "some group is cancelled: {:?}",
        runs.iter().map(|run| &run.chip.label).collect::<Vec<_>>()
    );
    assert_eq!(runs.last().unwrap().chip.label, "Cancelled");
    // No partial file: the only TIFFs are those of groups that finished.
    let done = runs.iter().filter(|run| run.chip.label == "Done").count();
    assert_eq!(OutputFiles::tiffs(&folder).len(), done);
    // The batch is over, so the wizard can be closed.
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(window.try_find("wizard-close").is_some());
    });
}

/// Switching a left-out frame on and pressing Re-fuse fuses the group again and overwrites its TIFF.
#[gpui_kit::test]
async fn processing_step_reinclude_refuses_group(cx: &mut TestAppContext) {
    let (window, shell, folder, group) = ProcessingWizard::outlier_setup(cx, "wiz_proc_refuse");
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));
    ShellHarness::settle(cx, "batch", |cx| WizardHarness::batch_finished(cx, &shell));
    ShellHarness::with_window(cx, window, |_, _| {});

    // The foreign frame is listed with its class and metrics, off.
    let run = ProcessingWizard::rows(cx, &shell).remove(0);
    let RunDetail::Output { .. } = &run.detail else {
        panic!("the group is done: {:?}", run.detail);
    };
    let outputs: Vec<_> = OutputFiles::tiffs(&folder)
        .into_iter()
        .filter(|path| path.parent() != Some(folder.as_path()))
        .collect();
    assert_eq!(outputs.len(), 1);
    let output = outputs[0].clone();
    let header = gpui_kit::ElementId::from(("left-out", group.0));
    let row = |item: u32| gpui_kit::ElementId::from(("left-out-row", item));
    ShellHarness::with_window(cx, window, |window, cx| {
        if window
            .try_find(ProbeWindow::at_element(row(3), "title"))
            .is_none()
        {
            window.click(header.clone(), cx);
        }
    });
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(ProbeWindow::at_element(row(3), "title"))
                .label(),
            Some("a_03.tif")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element(row(3), "badge"))
                .label(),
            Some("Excluded")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element(row(3), "switch"))
                .checked(),
            Some(false)
        );
        assert!(
            window
                .try_find(ProbeWindow::at_element(row(4), "title"))
                .is_none()
        );
    });
    let before = std::fs::read(&output).unwrap();

    // Switching it on and pressing Re-fuse fuses again, overwriting the TIFF.
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, ProbeWindow::at_element(row(3), "switch"), cx)
    });
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(ProbeWindow::at_element(row(3), "switch"))
                .checked(),
            Some(true)
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, ("refuse", group.0), cx)
    });
    // The footer offers Close while a re-fuse runs, so `batch_finished` holds
    // at once; the re-fuse is over when the file changed and the chip is Done.
    ShellHarness::settle(cx, "re-fuse", |cx| {
        WizardHarness::batch_finished(cx, &shell)
            && std::fs::read(&output).is_ok_and(|now| now != before)
            && ProcessingWizard::rows(cx, &shell)[0].chip.label == "Done"
    });
    let after: Vec<_> = OutputFiles::tiffs(&folder)
        .into_iter()
        .filter(|path| path.parent() == output.parent())
        .collect();
    assert_eq!(
        after,
        vec![output.clone()],
        "the same file, not a second one"
    );
    assert_eq!(ProcessingWizard::rows(cx, &shell)[0].chip.label, "Done");
    // The frame stays listed, now on; Close still closes.
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(ProbeWindow::at_element(row(3), "switch"))
                .checked(),
            Some(true)
        );
        assert!(window.try_find("wizard-close").is_some());
    });
}
