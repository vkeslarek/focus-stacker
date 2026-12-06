//! # Purpose
//! Test support for `ui-kit`: the helpers that several component tests share, as methods of the
//! types that own them.
//!
//! Only integration tests use this crate. It drives gpui headless through `gpui-kit`'s
//! `test-support` feature.
//!
//! # Module map
//! - `colour_code`: `ColourCode`, the hexadecimal text of a colour.
//! - `probe_window`: `ProbeWindow` and `Probe`, a headless window around one built element.
//!
//! # Data path
//! a component test builds an element → `ProbeWindow::open_probe` → bounds and colours of named
//! parts through `ProbeWindow::at` → the values the test asserts.

#![deny(missing_docs)]

mod colour_code;
mod probe_window;

pub use colour_code::ColourCode;
pub use probe_window::{Probe, ProbeWindow};
