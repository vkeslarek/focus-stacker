//! Presentation layer for the focus stacker. All rules live in `stacker-core`.

pub mod app;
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
pub const MIN_WIDTH: f32 = 1024.0;
pub const MIN_HEIGHT: f32 = 700.0;

/// The application window.
pub struct AppWindow;

impl AppWindow {
    /// Options of the application window.
    pub fn options() -> WindowOptions {
        WindowOptions {
            window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
            ..Default::default()
        }
    }
}
