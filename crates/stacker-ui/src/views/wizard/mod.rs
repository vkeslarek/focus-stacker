//! The stacking wizard as a modal dialog: a stepper over the three core
//! steps, the body of the current step, and the buttons whose state the core
//! decides (WIZ-01, STK-01). Nothing here decides anything: every label,
//! enabled state and step comes from `Wizard`.

use crate::bridge::CoreBridge;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::stepper::{Stepper, StepperItem};
use gpui_kit::component::{ActiveTheme, Disableable, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};
use stacker_core::wizard::Step;

/// Width of the dialog.
const DIALOG_WIDTH: f32 = 920.0;
/// Height of the scrolling body of a step.
const BODY_HEIGHT: f32 = 440.0;

/// Opens the wizard for the selected groups and shows it as a dialog. Does
/// nothing when the core refuses (no group selected, wizard already open).
pub fn open_wizard_dialog(bridge: Entity<CoreBridge>, window: &mut Window, cx: &mut App) {
    if bridge.update(cx, |b, cx| b.open_wizard(cx)).is_err() {
        return;
    }
    let view = cx.new(|cx| WizardDialog::new(bridge, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        // Only the wizard's own buttons close it: the core says when it can.
        dialog
            .title("Focus stacking")
            .w(px(DIALOG_WIDTH))
            .close_button(false)
            .overlay_closable(false)
            .keyboard(false)
            .child(view.clone())
    });
}

pub struct WizardDialog {
    bridge: Entity<CoreBridge>,
}

impl WizardDialog {
    pub fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        WizardDialog { bridge }
    }

    fn stepper(step: Step) -> Stepper {
        let current = Step::ALL.iter().position(|s| *s == step).unwrap_or(0);
        Stepper::new("wizard-stepper")
            .selected_index(current)
            .disabled(true)
            .items(Step::ALL.iter().enumerate().map(|(n, s)| {
                let title: SharedString = s.title().into();
                StepperItem::new().child(
                    div()
                        .id(("wizard-step", n as u32))
                        .test_support()
                        .aria_label(title.clone())
                        .aria_selected(n == current)
                        .child(title),
                )
            }))
    }

    /// Back / Next / Start / Cancel / Close for the step the core is on.
    fn footer(&self, step: Step, cx: &mut Context<Self>) -> impl IntoElement {
        let (blocked, can_close, running) = {
            let session = self.bridge.read(cx).session();
            let wizard = session.wizard();
            (
                wizard.and_then(|w| w.next_blocked()),
                wizard.is_some_and(|w| w.can_close()),
                session.batch_running(),
            )
        };
        let bridge = self.bridge.clone();
        let cancel = {
            let bridge = bridge.clone();
            move |_: &_, window: &mut Window, cx: &mut App| {
                // Before processing it closes the wizard; while the batch
                // runs it cancels the batch and the wizard stays open.
                if running {
                    bridge.update(cx, |b, cx| b.cancel_batch(cx));
                } else if bridge.update(cx, |b, cx| b.close_wizard(cx)).is_ok() {
                    window.close_dialog(cx);
                }
            }
        };
        let back = {
            let bridge = bridge.clone();
            move |_: &_, _: &mut Window, cx: &mut App| {
                bridge.update(cx, |b, cx| {
                    let _ = b.wizard_back(cx);
                });
            }
        };
        let next = {
            let bridge = bridge.clone();
            move |_: &_, _: &mut Window, cx: &mut App| {
                bridge.update(cx, |b, cx| {
                    let _ = b.wizard_next(cx);
                });
            }
        };
        let start = {
            let bridge = bridge.clone();
            move |_: &_, _: &mut Window, cx: &mut App| {
                bridge.update(cx, |b, cx| {
                    let _ = b.start_processing(cx);
                });
            }
        };
        let close = {
            let bridge = bridge.clone();
            move |_: &_, window: &mut Window, cx: &mut App| {
                if bridge.update(cx, |b, cx| b.close_wizard(cx)).is_ok() {
                    window.close_dialog(cx);
                }
            }
        };

        let next_disabled = blocked.is_some();
        h_flex()
            .id("wizard-footer")
            .test_support()
            .gap_2()
            .items_center()
            .justify_end()
            .when_some(blocked.filter(|_| step == Step::Frames), |this, message| {
                let message: SharedString = message.into();
                this.child(
                    div()
                        .id("wizard-blocked")
                        .test_support()
                        .aria_label(message.clone())
                        .flex_1()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(message),
                )
            })
            .when(step != Step::Frames, |this| this.child(div().flex_1()))
            .when(step != Step::Processing || running, |this| {
                this.child(
                    Button::new("wizard-cancel")
                        .label("Cancel")
                        .ghost()
                        .on_click(cancel),
                )
            })
            .when(step == Step::Method, |this| {
                this.child(Button::new("wizard-back").label("Back").on_click(back))
            })
            .when(step == Step::Frames, |this| {
                this.child(
                    Button::new("wizard-next")
                        .label("Next")
                        .primary()
                        .disabled(next_disabled)
                        .on_click(next),
                )
            })
            .when(step == Step::Method, |this| {
                this.child(
                    Button::new("wizard-start")
                        .label("Start")
                        .primary()
                        .on_click(start),
                )
            })
            .when(step == Step::Processing && can_close, |this| {
                this.child(
                    Button::new("wizard-close")
                        .label("Close")
                        .primary()
                        .on_click(close),
                )
            })
    }
}

impl Render for WizardDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(step) = self.bridge.read(cx).session().wizard().map(|w| w.step()) else {
            // The core dropped the wizard (another folder was opened): the
            // dialog has nothing left to show.
            window.defer(cx, |window, cx| window.close_dialog(cx));
            return div().id("wizard-dialog").into_any_element();
        };
        let groups: Vec<(u32, SharedString)> = self
            .bridge
            .read(cx)
            .session()
            .wizard()
            .map(|w| {
                w.groups()
                    .iter()
                    .map(|g| (g.id.0, SharedString::from(g.name.clone())))
                    .collect()
            })
            .unwrap_or_default();
        let body = v_flex()
            .gap_2()
            .children(groups.into_iter().map(|(id, name)| {
                div()
                    .id(("wizard-group", id))
                    .test_support()
                    .aria_label(name.clone())
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(name)
            }));
        v_flex()
            .id("wizard-dialog")
            .test_support()
            .gap_4()
            .child(Self::stepper(step))
            .child(
                div()
                    .id("wizard-body")
                    .h(px(BODY_HEIGHT))
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(self.footer(step, cx))
            .into_any_element()
    }
}
