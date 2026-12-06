//! T71: the application (BROW-01, BROW-02, STK-01). The first two tests run
//! through `ApplicationShell` (T56), and so does the full flow (T63).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use stacker_core::testkit::files::TestFiles;
use stacker_ui_fixtures::{
    OutputFiles, ProbeWindow, ShellHarness, SyntheticFolder, TemporaryFolder, WizardHarness,
};
use std::path::PathBuf;

/// Drives a shell that holds a batch of groups to stack.
struct BatchShell;

impl BatchShell {
    /// `groups` brackets of four 480 x 320 frames, one library group each, in an
    /// `ApplicationShell` window, thumbnails ready.
    fn open(
        cx: &mut TestAppContext,
        name: &str,
        groups: u32,
    ) -> (
        AnyWindowHandle,
        Entity<stacker_ui::application::ApplicationShell>,
        PathBuf,
    ) {
        let folder = TemporaryFolder::create(name);
        for group in 0..groups {
            for frame in 0..4 {
                let path = folder.join(format!("g{group}_{frame}.png"));
                TestFiles::write_scene(&path, 7, 480, 320).unwrap();
                TestFiles::set_modified_time(&path, 1_000 * (i64::from(group) + 1) + frame)
                    .unwrap();
            }
        }
        std::fs::create_dir_all(folder.join("other")).unwrap();
        let (window, shell) = ShellHarness::open(cx, &folder);
        ShellHarness::settle(cx, "thumbnails", |cx| {
            ShellHarness::thumbnails_ready(cx, &shell)
        });
        for group in 0..groups {
            ShellHarness::group_items(cx, &shell, group * 4, group * 4 + 3);
        }
        (window, shell, folder)
    }

    /// Checks every group, opens the wizard and starts the batch.
    fn start(cx: &mut TestAppContext, shell: &Entity<stacker_ui::application::ApplicationShell>) {
        use stacker_core::api::Command;
        for group in ShellHarness::group_ids(&ShellHarness::browser_view(cx, shell)) {
            ShellHarness::command(
                cx,
                shell,
                Command::SetGroupChecked {
                    group,
                    checked: true,
                },
            )
            .unwrap();
        }
        for command in [Command::OpenWizard, Command::Next, Command::StartStacking] {
            ShellHarness::command(cx, shell, command).unwrap();
        }
    }

    /// Whether the wizard shows the batch stacking.
    fn is_running(
        cx: &mut TestAppContext,
        shell: &Entity<stacker_ui::application::ApplicationShell>,
    ) -> bool {
        let handle = shell.read_with(cx, |application_shell, _| {
            application_shell.handle().clone()
        });
        handle.update(cx, |core_handle, _| {
            core_handle.wizard().is_some_and(|wizard| {
                matches!(
                    &wizard.body,
                    stacker_core::api::WizardBody::Processing(p) if p.heading.starts_with("Stacking")
                )
            })
        })
    }
}

/// The shell opens the start folder it is given and lists its images as ready tiles.
#[gpui_kit::test]
async fn application_opens_start_directory_and_lists_images(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("app_start");
    SyntheticFolder::write_bracket(&folder, "shot", 3, 1_000);
    // The window is built the way `main` builds it: from the start directory.
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });

    let view = ShellHarness::browser_view(cx, &shell);
    let current = view
        .toolbar
        .crumbs
        .iter()
        .find(|crumb| crumb.current)
        .map(|crumb| crumb.path.clone());
    assert_eq!(current, Some(folder));
    ShellHarness::with_window(cx, window, |window, _| {
        for (position, name) in ["shot0.png", "shot1.png", "shot2.png"].iter().enumerate() {
            let tile = window.find(("item", position as u32));
            assert_eq!(tile.label(), Some(*name));
            assert!(
                window
                    .try_find((
                        gpui_kit::ElementId::from(("item", position as u32)),
                        "skeleton"
                    ))
                    .is_none()
            );
        }
        assert!(window.try_find("toolbar").is_some());
    });
}

/// Leaving the folder during a batch asks first: keeping the batch changes nothing, confirming cancels it.
#[gpui_kit::test]
async fn navigating_during_batch_asks_before_cancelling(cx: &mut TestAppContext) {
    use stacker_core::api::Command;
    let (window, shell, folder) = BatchShell::open(cx, "app_nav_guard", 6);
    // The gate holds every decode, so the batch cannot finish before the dialogs are answered.
    let gate = stacker_core::testkit::gate::FrameGate::closed();
    let handle = shell.read_with(cx, |application_shell, _| {
        application_shell.handle().clone()
    });
    handle.update(cx, |core_handle, _| {
        core_handle
            .mutable_stacker()
            .set_frame_source(gate.factory())
    });
    BatchShell::start(cx, &shell);
    assert!(BatchShell::is_running(cx, &shell));
    let other = folder.join("other");
    let dialog = |part: &'static str| (gpui_kit::ElementId::from("confirm-dialog"), part);

    // Leaving the folder is asked for the way a shortcut or the folder prompt
    // would: through the command. "Keep stacking" leaves the listing and the
    // batch alone.
    assert!(matches!(
        ShellHarness::command(cx, &shell, Command::OpenFolder(other.clone())),
        Ok(stacker_core::api::Outcome::NeedsConfirmation(_))
    ));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, _| {
        assert!(
            window.try_find(dialog("confirm")).is_some(),
            "the dialog is open"
        );
        assert!(
            window
                .find(dialog("confirm"))
                .label()
                .unwrap()
                .contains("Cancel batch")
        );
        assert!(
            window
                .find(dialog("cancel"))
                .label()
                .unwrap()
                .contains("Keep stacking")
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click(dialog("cancel"), cx));
    cx.run_until_parked();
    assert_eq!(ShellHarness::current_folder_of(cx, &shell), folder);
    assert!(BatchShell::is_running(cx, &shell));
    assert!(
        !ShellHarness::browser_view(cx, &shell)
            .sections
            .iter()
            .all(|section| section.tiles.is_empty())
    );

    // "Cancel batch and leave" navigates and the batch ends cancelled.
    assert!(matches!(
        ShellHarness::command(cx, &shell, Command::OpenFolder(other.clone())),
        Ok(stacker_core::api::Outcome::NeedsConfirmation(_))
    ));
    cx.run_until_parked();
    ShellHarness::with_window(cx, window, |window, cx| window.click(dialog("confirm"), cx));
    ShellHarness::settle(cx, "navigation", |cx| {
        ShellHarness::current_folder_of(cx, &shell) == other
    });
    assert!(!BatchShell::is_running(cx, &shell));
    assert!(handle.update(cx, |core_handle, _| core_handle.wizard().is_none()));
    // The batch was cancelled while the gate was closed: let the worker go on and see it.
    gate.open();
    // The worker stops after the current frame operation: wait for it, then
    // the batch has not stacked every group.
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert!(
        OutputFiles::stacked_tiffs(&folder).len() < 6,
        "the batch was cancelled: {} of 6 groups were stacked",
        OutputFiles::stacked_tiffs(&folder).len()
    );
}

/// A folder of two brackets is grouped, stacked through the wizard and written as one TIFF per group.
#[gpui_kit::test]
async fn full_flow_from_folder_to_tiffs(cx: &mut TestAppContext) {
    let folder = TemporaryFolder::create("app_full_flow");
    // Two brackets far apart in time: two groups.
    // Frames large enough for the outlier metrics (they compare planes reduced
    // to 1/8), so processing does not leave them out as unmeasurable.
    for (prefix, base) in [("a", 1_000), ("b", 100_000)] {
        for frame in 0..3 {
            let path = folder.join(format!("{prefix}{frame}.png"));
            TestFiles::write_scene(&path, 7, 480, 320).unwrap();
            TestFiles::set_modified_time(&path, base + frame).unwrap();
        }
    }
    let (window, shell) = ShellHarness::open(cx, &folder);
    ShellHarness::settle(cx, "thumbnails", |cx| {
        ShellHarness::thumbnails_ready(cx, &shell)
    });

    ShellHarness::with_window(cx, window, |window, cx| {
        window.click("group-automatically", cx)
    });
    ShellHarness::settle(cx, "grouping", |cx| {
        !matches!(
            ShellHarness::browser_view(cx, &shell).toolbar.group_button,
            stacker_core::api::GroupButtonView::Running { .. }
        )
    });
    let groups = ShellHarness::group_ids(&ShellHarness::browser_view(cx, &shell));
    assert_eq!(groups.len(), 2, "two brackets, two groups");

    for group in &groups {
        ShellHarness::with_window(cx, window, |window, cx| {
            window.click(
                ProbeWindow::at_element(
                    ProbeWindow::at_element(("group", group.0), "header"),
                    "checkbox",
                ),
                cx,
            );
        });
    }
    ShellHarness::with_window(cx, window, |window, cx| window.click("focus-stacking", cx));
    cx.run_until_parked();
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-start", cx));
    ShellHarness::settle(cx, "batch", |cx| WizardHarness::batch_finished(cx, &shell));
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-close", cx));
    ShellHarness::settle(cx, "dialog closed", |cx| {
        !WizardHarness::is_open(cx, window)
    });

    assert!(WizardHarness::view(cx, &shell).is_none());
    assert_eq!(
        OutputFiles::stacked_tiffs(&folder).len(),
        2,
        "one TIFF per group"
    );
}
