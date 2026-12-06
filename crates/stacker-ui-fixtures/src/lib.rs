//! # Purpose
//! Test support for `stacker-ui`: the helpers that several UI tests share, as methods of the
//! types that own them.
//!
//! Only integration tests use this crate. It drives gpui headless through `gpui-kit`'s
//! `test-support` feature, reaches the core only through `stacker_core::api` (the boundary test
//! of `stacker-ui` scans this crate too) and writes its files under cargo's target directory.
//!
//! # Module map
//! - `command_recorder`: `CommandRecorder`, a `Dispatch` that records the commands a widget sends.
//! - `core_handle`: `Core`, a real core over a folder, shared with the closures a widget calls.
//! - `output_files`: `OutputFiles`, which lists the files a run left in a folder.
//! - `shell_harness`: `ShellHarness`, which opens the shell on a folder and drives it.
//! - `synthetic_folder`: `SyntheticFolder`, which writes the synthetic frames a test opens.
//! - `temporary_folder`: `TemporaryFolder`, the folders a UI test writes under the target temp
//!   directory.
//! - `widget_probe`: `WidgetProbe`, which opens the headless windows of the widget tests.
//! - `wizard_harness`: `WizardHarness`, which drives the wizard of a shell in a headless window.
//!
//! # Data path
//! `SyntheticFolder` writes frames to a `TemporaryFolder` → `Core` or `ShellHarness` opens them
//! → `WizardHarness` and `WidgetProbe` drive the views → `CommandRecorder` and `OutputFiles`
//! hand back what the test asserts.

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
