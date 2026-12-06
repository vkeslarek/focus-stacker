//! T63: the Frames step inside the wizard (SCRW-01, Wizard AC 2-4, OUT-01).
//! Ported: same names, now through `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_ui_fixtures::{ProbeWindow, ShellHarness, WizardHarness};

/// The Frames step is ready at once: no group is analysing and every frame is listed.
#[gpui_kit::test]
async fn frames_step_is_ready_at_once(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_frames_ready", 3, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    // No waiting: every group already lists its frames and Next is open; there
    // is no analysis bar and the rows say nothing about classes.
    let view = WizardHarness::view(cx, &shell).unwrap();
    assert!(view.footer.buttons.iter().all(|button| button.enabled));
    let frames = WizardHarness::frames_view(cx, &shell);
    ShellHarness::with_window(cx, window, |window, _| {
        assert_ne!(window.find("wizard-next").disabled(), Some(true));
        for group in &frames.groups {
            assert!(
                window
                    .try_find(("analysis-progress", group.group.0))
                    .is_none()
            );
            assert_eq!(group.frames.len(), 3);
            for frame in &group.frames {
                window.find(WizardHarness::frame_switch(frame.item));
            }
        }
    });
}

/// The Frames step lists the frames of each group with their toggles.
#[gpui_kit::test]
async fn frames_step_lists_frames_with_toggles(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_frames_list", 1, 4);
    WizardHarness::open(cx, window, &shell, &ids);
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    assert_eq!(cards.len(), 4);
    ShellHarness::with_window(cx, window, |window, _| {
        for card in &cards {
            // File name and a switch, all on.
            let row = window.find(ProbeWindow::at_element(("frame", card.item.0), "name"));
            assert_eq!(row.label(), Some(card.name.as_str()));
            assert_eq!(
                window
                    .find(WizardHarness::frame_switch(card.item))
                    .checked(),
                Some(true)
            );
        }
    });

    // The switch is a control: clicking it flips the core's toggle, and back.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(WizardHarness::frame_switch(cards[1].item), cx)
    });
    let (_, now) = WizardHarness::first_group_frames(cx, &shell);
    assert!(!now[1].on, "clicking the switch turned the frame off");
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(WizardHarness::frame_switch(cards[1].item))
                .checked(),
            Some(false)
        );
    });
}

/// Next is disabled and the footer explains why when a group has too few frames.
#[gpui_kit::test]
async fn next_disabled_with_group_message(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, "wiz_frames_next", 2, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);

    ShellHarness::with_window(cx, window, |window, _| {
        assert_ne!(window.find("wizard-next").disabled(), Some(true));
        assert!(window.try_find("wizard-blocked").is_none());
    });

    // Leave one frame on in the first group.
    for card in &cards[1..] {
        ShellHarness::with_window(cx, window, |window, cx| {
            window.click(WizardHarness::frame_switch(card.item), cx)
        });
    }
    let message = WizardHarness::view(cx, &shell)
        .unwrap()
        .footer
        .message
        .expect("the core says why Next is closed")
        .text;
    assert!(message.ends_with("needs at least 2 frames"), "{message}");
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(window.find("wizard-next").disabled(), Some(true));
        assert_eq!(
            window.find("wizard-blocked").label(),
            Some(message.as_str())
        );
    });

    // Back to two frames: enabled again, message gone.
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(WizardHarness::frame_switch(cards[1].item), cx)
    });
    ShellHarness::with_window(cx, window, |window, _| {
        assert_ne!(window.find("wizard-next").disabled(), Some(true));
        assert!(window.try_find("wizard-blocked").is_none());
    });
}
