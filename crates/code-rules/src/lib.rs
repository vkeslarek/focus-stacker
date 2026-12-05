//! # Purpose
//! The guards of `docs/rust-practices.md`. Every rule is a ratchet: the findings of a rule over
//! one crate are compared with the lines of `crates/<crate>/code-rules/<rule>.allow`, and the
//! test fails when the two sets differ in either direction. A change that adds a violation fails;
//! a change that fixes one deletes its line.
//!
//! # Module map
//! - `workspace`: finds the workspace and its crates' sources.
//! - `file`: one parsed `.rs` file and the facts the rules read.
//! - `facts`: the walk over the syntax tree that collects those facts.
//! - `rule`: the `Rule` trait and the `Finding` it returns.
//! - `allowance`: the allowance files and the comparison with the findings.
//! - `glossary`: the parsed tables of `docs/glossary.md`.
//! - `guard`: runs one rule over one crate.
//! - `signature`: the signature of an assertion, for the test pins.
//! - `rules`: the rules themselves.
//!
//! # Data path
//! crate folder → `SourceTree::files` → `Rule::findings` → `Allowance::compare` → `Verdict`.
#![deny(missing_docs)]

pub mod allowance;
pub mod facts;
pub mod file;
pub mod glossary;
pub mod guard;
pub mod rule;
pub mod rules;
pub mod signature;
pub mod workspace;

pub use allowance::{Allowance, AllowanceFailure, Line, Verdict};
pub use facts::{
    DocLine, Facts, FunctionFact, FunctionParent, IdentifierFact, ImplFact, ItemFact, ItemKind,
    SiteFact, Suppression,
};
pub use file::{ParseFailure, RustFile};
pub use glossary::{Glossary, GlossaryEntry};
pub use guard::Guard;
pub use rule::{Finding, Rule};
pub use signature::AssertionSignature;
pub use workspace::{SourceTree, Workspace};
