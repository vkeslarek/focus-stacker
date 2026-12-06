//! # Purpose
//! Test support for `stacker-core`: the helpers that several integration tests share, as methods
//! of the types that own them.
//!
//! Only integration tests use this crate. A unit test inside `stacker-core` uses
//! `stacker_core::testkit` instead, because this crate links the non-test build of the core and
//! its types would be a second copy of the unit test's own.
//!
//! # Module map
//! - `classification_run`: `ClassificationRun`, which classifies in-memory frames as the pipeline
//!   does.
//! - `fusion_run`: `FusionRun`, the fusion methods on the shared stack, compared with the ground
//!   truth.
//! - `group_job_builder`: `GroupJobBuilder`, the `GroupJob`s that tests feed to the pipeline and
//!   the batch.
//! - `grouping_run`: `GroupingRun`, the automatic grouping.
//! - `peak_memory`: `PeakMemory`, the resident memory of the test process (real-data targets).
//! - `real_image_set`: `RealImageSet`, the maintainer's photos (real-data targets).
//! - `session_driver`: `SessionDriver`, which drives the events of a `Session` or a `Stacker`.
//! - `stack_frames`: `StackFrames`, the frames of a stack that share the reference geometry.
//! - `synthetic_bracket`: `SyntheticBracket`, synthetic focus brackets, each frame sharp in one
//!   depth band.
//! - `temporary_folder`: `TemporaryFolder`, the folders and files a test writes under the target
//!   temp directory.
//!
//! # Data path
//! `SyntheticBracket` writes frames to a `TemporaryFolder` → `GroupingRun`, `GroupJobBuilder`,
//! `StackFrames` → `ClassificationRun`, `FusionRun`, `SessionDriver` → the values a test asserts.

#![deny(missing_docs)]

mod classification_run;
mod fusion_run;
mod group_job_builder;
mod grouping_run;
mod peak_memory;
mod real_image_set;
mod session_driver;
mod stack_frames;
mod synthetic_bracket;
mod temporary_folder;

pub use classification_run::ClassificationRun;
pub use fusion_run::FusionRun;
pub use group_job_builder::GroupJobBuilder;
pub use grouping_run::GroupingRun;
pub use peak_memory::PeakMemory;
pub use real_image_set::RealImageSet;
pub use session_driver::SessionDriver;
pub use stack_frames::StackFrames;
pub use synthetic_bracket::SyntheticBracket;
pub use temporary_folder::TemporaryFolder;
