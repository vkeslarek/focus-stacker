//! The stacking wizard seen through the shell: opening it, reading its steps and scrolling it.

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, ElementId, Entity, ScrollDelta, TestAppContext, Window, point, px,
};
use stacker_core::api::{
    Command, FooterAction, FrameCardView, FramesView, GroupId, ItemId, MethodView, ProcessingView,
    WizardBody, WizardView,
};
use stacker_ui::application::ApplicationShell;

use ui_kit_fixtures::ProbeWindow;

use crate::ShellHarness;

/// Drives the wizard of a shell in a headless window.
pub struct WizardHarness;

impl WizardHarness {
    /// Checks `groups` and presses "Focus stacking".
    pub fn open(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        shell: &Entity<ApplicationShell>,
        groups: &[GroupId],
    ) {
        for &group in groups {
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
        ShellHarness::with_window(cx, window, |window, cx| window.click("focus-stacking", cx));
        cx.run_until_parked();
    }

    /// The wizard the shell draws, if any.
    pub fn view(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> Option<WizardView> {
        let handle = shell.read_with(cx, |shell, _| shell.handle().clone());
        handle.update(cx, |handle, _| handle.wizard().cloned())
    }

    /// Switches every decodable frame on, so Next never depends on a toggle a
    /// test left off.
    pub fn switch_all_frames_on(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) {
        let Some(WizardView {
            body: WizardBody::Frames(frames),
            ..
        }) = Self::view(cx, shell)
        else {
            return;
        };
        for group in frames.groups {
            for card in group.frames {
                if !card.on && card.enabled && card.broken.is_none() {
                    ShellHarness::command(
                        cx,
                        shell,
                        Command::SetFrameOn {
                            group: group.group,
                            item: card.item,
                            on: true,
                        },
                    )
                    .unwrap();
                }
            }
        }
    }

    /// The Method step of the wizard.
    pub fn method_view(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> MethodView {
        let Some(WizardView {
            body: WizardBody::Method(method),
            ..
        }) = Self::view(cx, shell)
        else {
            panic!("the Method step");
        };
        method
    }

    /// The Frames step of the wizard.
    pub fn frames_view(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> FramesView {
        let Some(WizardView {
            body: WizardBody::Frames(frames),
            ..
        }) = Self::view(cx, shell)
        else {
            panic!("the Frames step");
        };
        frames
    }

    /// The switch of frame `item`.
    pub fn frame_switch(item: ItemId) -> ElementId {
        ProbeWindow::at_element(("frame", item.0), "switch")
    }

    /// The stepper entry `number`.
    pub fn step_id(number: usize) -> ElementId {
        let name: &'static str = Box::leak(format!("step-{number}").into_boxed_str());
        ProbeWindow::at_element("wizard-stepper", name)
    }

    /// The frames of the wizard's first group, as the Frames step lists them.
    pub fn first_group_frames(
        cx: &mut TestAppContext,
        shell: &Entity<ApplicationShell>,
    ) -> (GroupId, Vec<FrameCardView>) {
        let Some(WizardView {
            body: WizardBody::Frames(frames),
            ..
        }) = Self::view(cx, shell)
        else {
            panic!("the Frames step");
        };
        let first = frames.groups.into_iter().next().expect("a group");
        (first.group, first.frames)
    }

    /// Whether the dialog is open.
    pub fn is_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
        ShellHarness::with_window(cx, window, |window, _| {
            window.try_find("wizard-dialog").is_some()
        })
    }

    /// The Processing view, if the wizard is there.
    pub fn processing_view(
        cx: &mut TestAppContext,
        shell: &Entity<ApplicationShell>,
    ) -> Option<ProcessingView> {
        match Self::view(cx, shell)?.body {
            WizardBody::Processing(processing) => Some(processing),
            _ => None,
        }
    }

    /// The batch is over: the footer offers Close.
    pub fn batch_finished(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> bool {
        Self::view(cx, shell).is_some_and(|wizard| {
            matches!(wizard.body, WizardBody::Processing(_))
                && wizard
                    .footer
                    .buttons
                    .iter()
                    .any(|button| button.action == FooterAction::Close)
        })
    }

    /// Scrolls the wizard body until `id` lies inside it.
    pub fn reveal(window: &mut Window, id: impl Into<ElementId>, cx: &mut App) {
        let id = id.into();
        for _ in 0..40 {
            let target = window.find(id.clone()).bounds();
            let body = window.find("wizard-body").bounds();
            let (top, bottom) = (target.origin.y, target.origin.y + target.size.height);
            let delta_y = if top < body.origin.y {
                px(120.0)
            } else if bottom > body.origin.y + body.size.height {
                px(-120.0)
            } else {
                return;
            };
            window.scroll(
                "wizard-body",
                ScrollDelta::Pixels(point(px(0.0), delta_y)),
                cx,
            );
        }
        panic!("{id:?} stays out of the wizard body");
    }

    /// Clicks `id` after scrolling it into the wizard body.
    pub fn body_click(window: &mut Window, id: impl Into<ElementId>, cx: &mut App) {
        let id = id.into();
        Self::reveal(window, id.clone(), cx);
        window.click(id, cx);
    }
}
