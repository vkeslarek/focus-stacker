//! The Processing step: one row per group with its state and progress while
//! the batch runs, and its final state (output path, reason or cancelled)
//! once it has ended (WIZ-01 AC 7, 9; STK-01). The Cancel and Close buttons
//! live in the dialog footer, enabled by the core. A done group lists the
//! frames processing left out or flagged, with the metrics that decided it,
//! a switch per excluded frame to put it back, and a Re-fuse button that
//! fuses again from the kept alignment (WIZ-01 AC 10).

use super::frames::frame_summary;
use crate::bridge::CoreBridge;
use gpui_kit::component::button::Button;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div,
};
use stacker_core::library::{GroupId, ItemId};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::stack::batch::{GroupRun, GroupRunState};
use stacker_core::wizard::WizardFrame;

/// What a group row says about its state.
pub fn run_state_text(state: &GroupRunState) -> String {
    match state {
        GroupRunState::Queued => "queued".to_owned(),
        GroupRunState::Aligning => "aligning".to_owned(),
        GroupRunState::Checking => "checking frames".to_owned(),
        GroupRunState::Fusing => "fusing".to_owned(),
        GroupRunState::Done { output } => format!("done: {}", output.display()),
        GroupRunState::Failed { reason } => format!("failed: {reason}"),
        GroupRunState::Cancelled => "cancelled".to_owned(),
    }
}

#[derive(IntoElement)]
pub struct ProcessingStep {
    bridge: Entity<CoreBridge>,
}

impl ProcessingStep {
    pub fn new(bridge: Entity<CoreBridge>) -> Self {
        ProcessingStep { bridge }
    }

    /// The outliers of a done group: one row per excluded or suspect frame and
    /// the Re-fuse button.
    fn outlier_block(
        &self,
        group: GroupId,
        frames: &[(WizardFrame, SharedString)],
        cx: &App,
    ) -> AnyElement {
        let g = group.0;
        let rows = frames.iter().enumerate().map(|(i, (frame, name))| {
            let summary: SharedString = frame_summary(frame).into();
            let excluded = frame.class == Some(FrameClass::Excluded);
            let colour = if excluded {
                cx.theme().danger
            } else {
                cx.theme().warning
            };
            let toggle = {
                let bridge = self.bridge.clone();
                let item: ItemId = frame.item;
                move |on: &bool, _: &mut Window, cx: &mut App| {
                    let on = *on;
                    bridge.update(cx, |b, cx| {
                        b.reinclude(group, item, on, cx);
                    });
                }
            };
            h_flex()
                .id(SharedString::from(format!("outlier-{g}-{i}")))
                .test_support()
                .aria_label(SharedString::from(format!("{name}: {summary}")))
                .gap_3()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().truncate().child(name.clone()))
                        .child(div().text_xs().text_color(colour).child(summary)),
                )
                .when(excluded && frame.decode_error.is_none(), |this| {
                    this.child(
                        Switch::new(SharedString::from(format!("reinclude-{g}-{i}")))
                            .checked(frame.reincluded)
                            .on_click(toggle),
                    )
                })
                .into_any_element()
        });
        let refuse = {
            let bridge = self.bridge.clone();
            move |_: &_, _: &mut Window, cx: &mut App| {
                // A refusal (too few frames) leaves the group as it is.
                bridge.update(cx, |b, cx| {
                    let _ = b.refuse(group, cx);
                });
            }
        };
        v_flex()
            .id(SharedString::from(format!("outliers-{g}")))
            .test_support()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Frames left out or flagged by the analysis"),
            )
            .children(rows)
            .child(
                h_flex().justify_end().child(
                    Button::new(SharedString::from(format!("refuse-{g}")))
                        .label("Re-fuse")
                        .on_click(refuse),
                ),
            )
            .into_any_element()
    }

    fn group_row(name: SharedString, run: &GroupRun, cx: &App) -> AnyElement {
        let g = run.group.0;
        let text: SharedString = run_state_text(&run.state).into();
        let colour = match run.state {
            GroupRunState::Failed { .. } => cx.theme().danger,
            GroupRunState::Cancelled => cx.theme().warning,
            GroupRunState::Done { .. } => cx.theme().success,
            _ => cx.theme().muted_foreground,
        };
        let running = !run.state.is_final();
        v_flex()
            .id(("batch-row", g))
            .test_support()
            .gap_2()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .id(("batch-name", g))
                            .test_support()
                            .aria_label(name.clone())
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .id(("batch-state", g))
                            .test_support()
                            .aria_label(text.clone())
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(colour)
                            .child(text),
                    ),
            )
            .when(running, |this| {
                this.child(Progress::new(("batch-progress", g)).value(run.progress * 100.0))
            })
            .children(run.notes.iter().map(|note| {
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(SharedString::from(note.clone()))
            }))
            .into_any_element()
    }
}

impl RenderOnce for ProcessingStep {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (rows, finished, outliers) = {
            let wizard = self.bridge.read(cx).session().wizard();
            let name_of = |id| {
                wizard
                    .and_then(|w| w.groups().iter().find(|g| g.id == id))
                    .map(|g| SharedString::from(g.name.clone()))
                    .unwrap_or_default()
            };
            let batch = wizard.and_then(|w| w.batch());
            let rows: Vec<(SharedString, GroupRun)> = batch
                .map(|b| {
                    b.groups
                        .iter()
                        .map(|run| (name_of(run.group), run.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let library = self.bridge.read(cx).library();
            let outliers: Vec<(GroupId, Vec<(WizardFrame, SharedString)>)> = batch
                .map(|b| {
                    b.groups
                        .iter()
                        .filter_map(|run| {
                            let frames: Vec<_> = wizard?
                                .outliers(run.group)
                                .into_iter()
                                .map(|f| {
                                    let name = library
                                        .item(f.item)
                                        .map(|i| SharedString::from(i.file_name.clone()))
                                        .unwrap_or_default();
                                    (f.clone(), name)
                                })
                                .collect();
                            (!frames.is_empty()).then_some((run.group, frames))
                        })
                        .collect()
                })
                .unwrap_or_default();
            (rows, batch.is_some_and(|b| b.finished()), outliers)
        };
        let done = rows.iter().filter(|(_, r)| r.state.is_final()).count();
        let summary: SharedString = if finished {
            "Finished".to_owned()
        } else {
            format!("{done} of {} groups finished", rows.len())
        }
        .into();
        v_flex()
            .id("processing-step")
            .test_support()
            .gap_3()
            .child(
                div()
                    .id("batch-summary")
                    .test_support()
                    .aria_label(summary.clone())
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(summary),
            )
            .children(rows.iter().map(|(name, run)| {
                let outliers = outliers.iter().find(|(g, _)| *g == run.group);
                v_flex()
                    .gap_2()
                    .child(Self::group_row(name.clone(), run, cx))
                    .when_some(outliers, |this, (g, frames)| {
                        this.child(self.outlier_block(*g, frames, cx))
                    })
            }))
    }
}
