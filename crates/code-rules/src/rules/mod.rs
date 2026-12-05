//! The rules of `docs/rust-practices.md`, one type each.

mod docs;
mod free_functions;
mod method_length;
mod suppressions;

pub use docs::{DocCodeBlocks, FileHeaders, MissingDocs};
pub use free_functions::FreeFunctions;
pub use method_length::MethodLength;
pub use suppressions::{ForbiddenModuleNames, LintSuppressions, MacroDefinitions};
