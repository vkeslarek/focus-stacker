//! The toolbar: path breadcrumb, navigation, automatic grouping with its
//! progress and confirmation, and the "Focus stacking" action (BROW-02,
//! GRP-02, STK-01).

use super::navigation::open_dir_guarded;
use super::wizard::open_wizard_dialog;
use crate::bridge::CoreBridge;
use gpui_kit::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::AlertDialog;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{Disableable, WindowExt, h_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, Render, Styled, TestSupportExt, Window, div, px,
};
use stacker_core::session::GroupOutcome;

pub struct Toolbar {
    bridge: Entity<CoreBridge>,
}

impl Toolbar {
    pub fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        Toolbar { bridge }
    }
}

/// Asks before replacing hand-edited groups (A13).
fn confirm_regroup(bridge: Entity<CoreBridge>, window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, move |_, _, cx| {
        let on_ok = bridge.clone();
        AlertDialog::new(cx)
            .confirm()
            .title("Replace all groups?")
            .description("The groups were edited by hand. Grouping again replaces all of them.")
            .ok_text("Replace")
            .cancel_text("Cancel")
            .on_ok(move |_, _, cx| {
                on_ok.update(cx, |b, cx| b.confirm_regroup(cx));
                true
            })
    });
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bridge = self.bridge.clone();
        let (dir, progress, running, stack_visible) = {
            let session = bridge.read(cx).session();
            (
                session.current_dir().map(|d| d.to_path_buf()),
                session.grouping_progress(),
                session.grouping_running(),
                session.library().stack_action_visible(),
            )
        };
        let parent = dir
            .as_ref()
            .and_then(|d| d.parent().map(|p| p.to_path_buf()));

        // One item per path component, so the whole path is readable.
        let crumbs: Vec<BreadcrumbItem> = dir
            .as_ref()
            .map(|d| {
                d.components()
                    .map(|c| BreadcrumbItem::new(c.as_os_str().to_string_lossy().into_owned()))
                    .collect()
            })
            .unwrap_or_default();

        let up = {
            let bridge = bridge.clone();
            let parent = parent.clone();
            move |_: &_, window: &mut Window, cx: &mut App| {
                if let Some(parent) = &parent {
                    open_dir_guarded(bridge.clone(), parent.clone(), window, cx);
                }
            }
        };
        let open_folder = {
            let bridge = bridge.clone();
            move |_: &_, window: &mut Window, cx: &mut App| {
                let chosen = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some("Open folder".into()),
                });
                let bridge = bridge.clone();
                let handle = window.window_handle();
                cx.spawn(async move |cx| {
                    if let Ok(Ok(Some(paths))) = chosen.await
                        && let Some(dir) = paths.first().cloned()
                    {
                        // A failed open keeps the previous listing.
                        let _ = cx.update_window(handle, |_, window, cx| {
                            open_dir_guarded(bridge.clone(), dir, window, cx);
                        });
                    }
                })
                .detach();
            }
        };
        let group_automatically = {
            let bridge = bridge.clone();
            move |_: &_, window: &mut Window, cx: &mut App| {
                let outcome = bridge.update(cx, |b, cx| b.group_automatically(cx));
                if outcome == GroupOutcome::NeedsConfirmation {
                    confirm_regroup(bridge.clone(), window, cx);
                }
            }
        };

        let focus_stacking = {
            let bridge = bridge.clone();
            move |_: &_, window: &mut Window, cx: &mut App| {
                open_wizard_dialog(bridge.clone(), window, cx);
            }
        };

        h_flex()
            .id("toolbar")
            .test_support()
            .gap_2()
            .p_2()
            .items_center()
            .child(
                Button::new("up")
                    .label("Up")
                    .disabled(parent.is_none())
                    .on_click(up),
            )
            .child(
                Button::new("open-folder")
                    .label("Open folder...")
                    .on_click(open_folder),
            )
            // A long path must not push the buttons out of the window.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(Breadcrumb::new().children(crumbs)),
            )
            .when_some(
                running.then_some(progress.unwrap_or(0.0)),
                |this, fraction| {
                    this.child(
                        div()
                            .w(px(160.))
                            .child(Progress::new("grouping-progress").value(fraction * 100.0)),
                    )
                },
            )
            .child(
                Button::new("group-automatically")
                    .label("Group Automatically")
                    .on_click(group_automatically),
            )
            .when(stack_visible, |this| {
                this.child(
                    Button::new("focus-stacking")
                        .label("Focus stacking")
                        .primary()
                        .on_click(focus_stacking),
                )
            })
    }
}
