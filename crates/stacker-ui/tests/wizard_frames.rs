//! T63: the Frames step inside the wizard (SCRW-01, Wizard AC 2-4, OUT-01).
//! Ported: same names, now through `AppShell`.
#![cfg(feature = "fixtures")]

mod common;
mod widget_support;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt;
use stacker_core::api::{WizardBody, WizardView};
use widget_support::*;

fn frames_of(
    cx: &mut TestAppContext,
    shell: &gpui_kit::Entity<stacker_ui::app::AppShell>,
) -> stacker_core::api::FramesView {
    let Some(WizardView {
        body: WizardBody::Frames(f),
        ..
    }) = wizard_view(cx, shell)
    else {
        panic!("the Frames step");
    };
    f
}

#[gpui_kit::test]
async fn frames_step_is_ready_at_once(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = shell_with_groups(cx, "wiz_frames_ready", 3, 3);
    open_wizard_shell(cx, window, &shell, &ids);
    // No waiting: every group already lists its frames and Next is open; there
    // is no analysis bar and the rows say nothing about classes.
    let view = wizard_view(cx, &shell).unwrap();
    assert!(view.footer.buttons.iter().all(|b| b.enabled));
    let frames = frames_of(cx, &shell);
    with_window(cx, window, |w, _| {
        assert_ne!(w.find("wizard-next").disabled(), Some(true));
        for g in &frames.groups {
            assert!(w.try_find(("analysis-progress", g.group.0)).is_none());
            assert_eq!(g.frames.len(), 3);
            for f in &g.frames {
                w.find(frame_switch(f.item));
            }
        }
    });
}

#[gpui_kit::test]
async fn frames_step_lists_frames_with_toggles(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = shell_with_groups(cx, "wiz_frames_list", 1, 4);
    open_wizard_shell(cx, window, &shell, &ids);
    let (_, cards) = first_group_frames(cx, &shell);
    assert_eq!(cards.len(), 4);
    with_window(cx, window, |w, _| {
        for card in &cards {
            // File name and a switch, all on.
            let row = w.find(at(("frame", card.item.0), "name"));
            assert_eq!(row.label(), Some(card.name.as_str()));
            assert_eq!(w.find(frame_switch(card.item)).checked(), Some(true));
        }
    });

    // The switch is a control: clicking it flips the core's toggle, and back.
    with_window(cx, window, |w, cx| w.click(frame_switch(cards[1].item), cx));
    let (_, now) = first_group_frames(cx, &shell);
    assert!(!now[1].on, "clicking the switch turned the frame off");
    with_window(cx, window, |w, _| {
        assert_eq!(w.find(frame_switch(cards[1].item)).checked(), Some(false));
    });
}

#[gpui_kit::test]
async fn next_disabled_with_group_message(cx: &mut TestAppContext) {
    let (window, shell, _dir, ids) = shell_with_groups(cx, "wiz_frames_next", 2, 3);
    open_wizard_shell(cx, window, &shell, &ids);
    all_frames_on(cx, &shell);
    let (_, cards) = first_group_frames(cx, &shell);

    with_window(cx, window, |w, _| {
        assert_ne!(w.find("wizard-next").disabled(), Some(true));
        assert!(w.try_find("wizard-blocked").is_none());
    });

    // Leave one frame on in the first group.
    for card in &cards[1..] {
        with_window(cx, window, |w, cx| w.click(frame_switch(card.item), cx));
    }
    let message = wizard_view(cx, &shell)
        .unwrap()
        .footer
        .message
        .expect("the core says why Next is closed")
        .text;
    assert!(message.ends_with("needs at least 2 frames"), "{message}");
    with_window(cx, window, |w, _| {
        assert_eq!(w.find("wizard-next").disabled(), Some(true));
        assert_eq!(w.find("wizard-blocked").label(), Some(message.as_str()));
    });

    // Back to two frames: enabled again, message gone.
    with_window(cx, window, |w, cx| w.click(frame_switch(cards[1].item), cx));
    with_window(cx, window, |w, _| {
        assert_ne!(w.find("wizard-next").disabled(), Some(true));
        assert!(w.try_find("wizard-blocked").is_none());
    });
}
