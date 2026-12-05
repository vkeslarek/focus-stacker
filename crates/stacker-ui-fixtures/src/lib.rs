//! Test support for `stacker-ui`: the helpers that several UI tests share, as methods of the
//! types that own them.
//!
//! Only integration tests use this crate. It drives gpui headless through `gpui-kit`'s
//! `test-support` feature, reaches the core only through `stacker_core::api` (the boundary test
//! of `stacker-ui` scans this crate too) and writes its files under cargo's target directory.
//!
//! - `CommandRecorder`: a `Dispatch` that records the commands a widget sends.
//! - `Core`: a real core over a folder, shared with the closures a widget calls.
//! - `WidgetProbe`: a dark-themed headless window around one built element.
//! - `ShellHarness`: the whole shell over a real core.
//! - `WizardHarness`: the stacking wizard seen through the shell.
//! - `SyntheticFolder`, `TemporaryFolder` and `OutputFiles`: the frames a test writes, the scratch
//!   folder they go to and the files it reads back.

#![deny(missing_docs)]

mod command_recorder;
mod core_handle;
mod output_files;
mod shell_harness;
mod synthetic_folder;
mod temporary_folder;
mod widget_probe;
mod wizard_harness;

pub use command_recorder::{CommandLog, CommandRecorder};
pub use core_handle::Core;
pub use output_files::OutputFiles;
pub use shell_harness::ShellHarness;
pub use synthetic_folder::SyntheticFolder;
pub use temporary_folder::TemporaryFolder;
pub use ui_kit_fixtures::ProbeWindow;
pub use widget_probe::WidgetProbe;
pub use wizard_harness::WizardHarness;
