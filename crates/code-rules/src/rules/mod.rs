//! The rules of `docs/rust-practices.md`, one type each.

mod architecture_document;
mod catalog;
mod crate_header;
mod dependency_arrows;
mod docs;
mod flow_order;
mod free_functions;
mod method_length;
mod names;
mod safety;
mod structure;
mod suppressions;
mod test_pins;
mod test_targets;

pub use architecture_document::{ArchitectureDocument, CrateIndex};
pub use catalog::RuleCatalog;
pub use crate_header::CrateHeader;
pub use dependency_arrows::{Arrows, DependencyArrows};
pub use docs::{DocCodeBlocks, FileHeaders, MissingDocs};
pub use flow_order::FlowOrder;
pub use free_functions::FreeFunctions;
pub use method_length::MethodLength;
pub use names::Names;
pub use safety::{PanicsInProduction, UnsafeSites};
pub use structure::{ImplLocation, SingleImplementerTraits};
pub use suppressions::{ForbiddenModuleNames, LintSuppressions, MacroDefinitions};
pub use test_pins::TestPins;
pub use test_targets::TestTargets;
