//! Presentation layer for the focus stacker. All rules live in `stacker-core`.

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

/// Smallest window the layout supports (A12).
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
