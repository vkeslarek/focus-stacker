//! The screens: compositions of the widgets over the core's view-data.

pub mod browser;
pub mod confirm;

pub use browser::{BrowserScreen, BrowserState, DragState};
pub use confirm::ConfirmDialog;
