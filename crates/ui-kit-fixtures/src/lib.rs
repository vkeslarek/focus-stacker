//! Test support for `ui-kit`: the helpers that several component tests share, as methods of the
//! types that own them.
//!
//! Only integration tests use this crate. It drives gpui headless through `gpui-kit`'s
//! `test-support` feature.

#![deny(missing_docs)]

mod colour_code;
mod probe_window;

pub use colour_code::ColourCode;
pub use probe_window::{Probe, ProbeWindow};
