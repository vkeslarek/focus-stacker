//! Opening a folder while a batch may be running: the core refuses and asks,
//! the user answers in a dialog (STK-01 edge case 4).

use crate::bridge::CoreBridge;
use gpui_kit::component::WindowExt;
use gpui_kit::component::dialog::AlertDialog;
use gpui_kit::{App, Entity, Window};
use stacker_core::session::NavOutcome;
use std::path::PathBuf;

/// Opens `dir`. When a batch is running the core changes nothing and the
/// dialog "Cancel the batch?" asks: "Cancel batch" navigates and ends the
/// batch cancelled, "Keep running" leaves the listing and the batch alone.
pub fn open_dir_guarded(
    bridge: Entity<CoreBridge>,
    dir: PathBuf,
    window: &mut Window,
    cx: &mut App,
) {
    let outcome = bridge.update(cx, |b, cx| b.open_dir(&dir, cx));
    if outcome != NavOutcome::ConfirmCancelBatch {
        return;
    }
    window.open_alert_dialog(cx, move |_, _, cx| {
        let (on_ok, on_cancel) = (bridge.clone(), bridge.clone());
        AlertDialog::new(cx)
            .confirm()
            .title("Cancel the batch?")
            .description("Stacking is still running. Opening another folder cancels it.")
            .ok_text("Cancel batch")
            .cancel_text("Keep running")
            .on_ok(move |_, _, cx| {
                on_ok.update(cx, |b, cx| {
                    b.resolve_navigation(true, cx);
                });
                true
            })
            .on_cancel(move |_, _, cx| {
                on_cancel.update(cx, |b, cx| {
                    b.resolve_navigation(false, cx);
                });
                true
            })
    });
}
