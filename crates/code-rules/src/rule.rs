//! The `Rule` trait and the `Finding` a rule returns.

use crate::facts::SiteFact;
use crate::file::RustFile;

/// One violation of a rule: where it is and what is wrong.
///
/// A finding is identified by its file and its owner path, never by a line number, so the
/// allowance files do not change when code above the item moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The file, relative to its crate, with forward slashes.
    pub file: String,
    /// The owner path of the item, for example `align::chain::solve_chain` or `Session::pump`.
    pub item: String,
    /// What is wrong and how to fix it.
    pub detail: String,
}

impl Finding {
    /// A finding of `file` for the item at `item`.
    pub fn new(file: &RustFile, item: impl Into<String>, detail: impl Into<String>) -> Self {
        Finding {
            file: file.path().to_string(),
            item: item.into(),
            detail: detail.into(),
        }
    }

    /// A finding for `site` of `file`, keyed `<owner>[<what>]`.
    pub fn of_site(file: &RustFile, site: &SiteFact, detail: &str) -> Self {
        Self::new(file, format!("{}[{}]", site.owner, site.what), detail)
    }

    /// A finding of the file at `path`, for a file that is not Rust source (the manifest).
    pub fn at(path: &str, item: impl Into<String>, detail: impl Into<String>) -> Self {
        Finding {
            file: path.to_string(),
            item: item.into(),
            detail: detail.into(),
        }
    }

    /// The text an allowance line carries for this finding: `<file> <item>`.
    pub fn key(&self) -> String {
        format!("{} {}", self.file, self.item)
    }
}

/// A rule of the code guidelines, checked over one file at a time.
pub trait Rule {
    /// The name of the rule: the stem of its allowance file and of its guard test.
    fn name(&self) -> &str;

    /// Every violation of the rule in `file`. A rule that needs all the files together keeps the
    /// default, which finds nothing, and implements `crate_findings`.
    fn findings(&self, _file: &RustFile) -> Vec<Finding> {
        Vec::new()
    }

    /// Every violation that only shows when all the crate's files are read together (an `impl`
    /// away from its type, a trait with one implementer). The default finds nothing.
    fn crate_findings(&self, _files: &[RustFile]) -> Vec<Finding> {
        Vec::new()
    }

    /// Every violation of the rule in the crate's `Cargo.toml`, given as text. Most rules read
    /// only source files and keep the default, which finds nothing.
    fn manifest_findings(&self, _manifest: &str) -> Vec<Finding> {
        Vec::new()
    }

    /// The reason a fresh allowance line for `finding` starts with, when the rule knows one
    /// (a language requirement, or a marker that the line may never be permanent).
    fn starting_reason(&self, _finding: &Finding) -> Option<String> {
        None
    }
}
