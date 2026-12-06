//! # Purpose
//! The desktop app of Focus Stacker: the screens and widgets that draw the view-data of
//! `stacker_core::api` and send commands back. All rules live in `stacker-core`.
//!
//! # Module map
//! - `application`: `ApplicationShell`, the window's root view.
//! - `cli`: `CommandLine`, the flags that print and exit (`--version`, `--licenses`).
//! - `core_handle`: `CoreHandle`, the facade shared with the views, and its change notice.
//! - `dispatch`: `EffectRouter` and `ToneMap`, which turn effects and tones into UI actions.
//! - `fixtures`: artboard fixtures for the design review (feature `fixtures`).
//! - `screens`: the browser, the wizard steps, the dialogs and the preferences.
//! - `thumbnails`: `ThumbnailCache`, which turns facade thumbnails into render images.
//! - `widgets`: the toolbar, the folder grid, the group sections, the bars and the panels.
//!
//! # Data path
//! a click → `Command` → `CoreHandle::execute` → `Stacker::execute` → `Outcome` and `Effect` →
//! `EffectRouter` → `CoreChanged` → `ApplicationShell` re-renders from the view-data.

#![deny(missing_docs)]

pub mod application;
pub mod cli;
pub mod core_handle;
pub mod dispatch;
#[cfg(feature = "fixtures")]
pub mod fixtures;
pub mod screens;
pub mod thumbnails;
pub mod widgets;

use gpui_kit::{WindowOptions, px, size};

/// The smallest window width the layout supports, in logical pixels (A12).
pub const MINIMUM_WIDTH: f32 = 1024.0;
/// The smallest window height the layout supports, in logical pixels.
pub const MINIMUM_HEIGHT: f32 = 700.0;

/// The application window.
pub struct ApplicationWindow;

impl ApplicationWindow {
    /// Options of the application window.
    pub fn options() -> WindowOptions {
        WindowOptions {
            window_min_size: Some(size(px(MINIMUM_WIDTH), px(MINIMUM_HEIGHT))),
            ..Default::default()
        }
    }
}
