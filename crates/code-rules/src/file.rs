//! One `.rs` file, parsed once, with the facts the rules read.

use std::fmt;

use crate::facts::{Collector, Facts};

/// A source file that could not be read or does not parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseFailure {
    /// The file, relative to its crate.
    pub file: String,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for ParseFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "cannot parse {}: {}; fix the file so every guard of its crate can read it",
            self.file, self.message
        )
    }
}

impl std::error::Error for ParseFailure {}

/// A parsed source file: its path, its text and the facts collected from its syntax tree.
pub struct RustFile {
    path: String,
    opens_with_header: bool,
    facts: Facts,
}

impl RustFile {
    /// Parses `source`, which lives at `path` relative to its crate (forward slashes).
    pub fn from_source(path: &str, source: &str) -> Result<RustFile, ParseFailure> {
        Self::from_source_marked(path, source, Self::is_test_path(path))
    }

    /// Parses `source` like `from_source`; `whole_file_is_test` marks a file that is test code
    /// as a whole (a file of a fixtures crate).
    pub fn from_source_marked(
        path: &str,
        source: &str,
        whole_file_is_test: bool,
    ) -> Result<RustFile, ParseFailure> {
        let tree = syn::parse_file(source).map_err(|error| ParseFailure {
            file: path.to_string(),
            message: error.to_string(),
        })?;
        let facts = Collector::collect(&tree, whole_file_is_test);
        Ok(RustFile {
            path: path.to_string(),
            opens_with_header: source.trim_start().starts_with("//!"),
            facts,
        })
    }

    /// The path relative to the crate, with forward slashes.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether the file starts with a `//!` comment.
    pub fn opens_with_header(&self) -> bool {
        self.opens_with_header
    }

    /// The facts collected from the syntax tree.
    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// Whether the file belongs to a crate's `testkit` module (`src/testkit.rs` or
    /// `src/testkit/`), which the test pins count as test code.
    pub fn is_testkit_path(path: &str) -> bool {
        path == "src/testkit.rs" || path.starts_with("src/testkit/")
    }

    /// Whether the whole file is test code: it sits under `tests/` or is a `tests.rs`
    /// or `*_tests.rs` module.
    pub fn is_test_path(path: &str) -> bool {
        let stem = path
            .rsplit('/')
            .next()
            .and_then(|name| name.strip_suffix(".rs"))
            .unwrap_or("");
        path.starts_with("tests/") || stem == "tests" || stem.ends_with("_tests")
    }
}
