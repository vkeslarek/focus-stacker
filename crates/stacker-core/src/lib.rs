//! # Purpose
//! Every rule of Focus Stacker: decoding, grouping, alignment, outlier detection, fusion, export,
//! the session and the wizard. The UI uses only the facade in [`api`]; `ARCHITECTURE.md` at the
//! repository root names the type that owns each stage.
//!
//! # Module map
//! - `align`: features, pairs, the chain, the model, refinement, the crop and the resampling.
//! - `api`: the facade (`Stacker`): commands in, owned view-data and change notices out.
//! - `error`: the `Error` and `Result` of the crate.
//! - `ffi`: the only place that holds `unsafe`: LibRaw, libvips and the memory-mapped files.
//! - `fusion`: the depth map and the pyramid merge, strip by strip.
//! - `grouping`: metadata rules, descriptors and SIFT verification that cut focus brackets.
//! - `image`: the pixel types (`Rgb16`, `Plane`, `StripF32`) and their filters.
//! - `io`: frame sources, thumbnails, metadata, file kinds, RAW and raster decoding, the frame cache,
//!   TIFF output.
//! - `jobs`: cancellation, event delivery and progress shared by every worker.
//! - `library`: the groups, the selection and the manual edits the UI shows.
//! - `outlier`: geometric, photometric and per-tile metrics that classify each frame.
//! - `platform`: operating-system rules as pure functions of the OS and the environment.
//! - `session`: owns the library and the workers; every state change happens in `Session::pump`.
//! - `stack`: settings, the per-group pipeline and the batch of groups.
//! - `testkit`: synthetic scenes and helpers for tests (feature `testkit`).
//! - `wizard`: the Frames, Method and Processing steps as a state machine.
//!
//! # Data path
//! folder → `library::Listing` → thumbnails and metadata (`io`) → `grouping` → `library` groups
//! → `wizard` plan → `stack::batch` → per group `stack::pipeline`: decode and cache (`io`) →
//! `align` → `outlier` → `fusion` → TIFF (`io::tiff`) → `session` events → `api` view-data.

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
