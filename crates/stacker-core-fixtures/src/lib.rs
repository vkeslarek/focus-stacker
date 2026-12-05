//! Test support for `stacker-core`: the helpers that several integration tests share, as methods
//! of the types that own them.
//!
//! Only integration tests use this crate. A unit test inside `stacker-core` uses
//! `stacker_core::testkit` instead, because this crate links the non-test build of the core and
//! its types would be a second copy of the unit test's own.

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
