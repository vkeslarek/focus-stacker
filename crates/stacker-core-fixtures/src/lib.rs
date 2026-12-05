//! Test support for `stacker-core`: the helpers that several integration tests share, as methods
//! of the types that own them.
//!
//! Only integration tests use this crate. A unit test inside `stacker-core` uses
//! `stacker_core::testkit` instead, because this crate links the non-test build of the core and
//! its types would be a second copy of the unit test's own.

mod fusion_run;
mod stack_frames;
mod synthetic_bracket;
mod temporary_folder;

pub use fusion_run::FusionRun;
pub use stack_frames::StackFrames;
pub use synthetic_bracket::SyntheticBracket;
pub use temporary_folder::TemporaryFolder;
