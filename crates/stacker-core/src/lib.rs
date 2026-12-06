//! The rules of Focus Stacker: decoding, grouping, alignment, outlier detection, fusion,
//! export, the session and the wizard. The UI uses only the facade in [`api`].

#![deny(missing_docs)]

pub mod align;
pub mod api;
pub mod error;
pub mod ffi;
pub mod fusion;
pub mod grouping;
pub mod image;
pub mod io;
pub mod jobs;
pub mod library;
pub mod outlier;
pub mod platform;
pub mod session;
pub mod stack;
#[cfg(feature = "testkit")]
pub mod testkit;
pub mod wizard;

pub use error::{Error, Result};
