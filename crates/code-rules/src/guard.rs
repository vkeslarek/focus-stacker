//! Runs one rule over one crate and compares it with the crate's allowance file.

use crate::allowance::{Allowance, AllowanceFailure, Verdict};
use crate::file::RustFile;
use crate::rule::{Finding, Rule};
use crate::workspace::{SourceTree, Workspace};

/// The environment variable that makes a guard write its allowance file when that file is
/// missing. It never touches a file that exists, and the guard still fails after writing, so
/// the new file is reviewed before the next run. A task that fixes code deletes lines by hand.
pub const WRITE_ALLOWANCE: &str = "CODE_RULES_WRITE_ALLOWANCE";

/// A rule held as a ratchet over one crate.
pub struct Guard;

impl Guard {
    /// Every finding of `rule` in `files`: file by file, then those that need all the files.
    pub fn findings(files: &[RustFile], rule: &dyn Rule) -> Vec<Finding> {
        let mut found: Vec<Finding> = files.iter().flat_map(|file| rule.findings(file)).collect();
        found.extend(rule.crate_findings(files));
        found
    }

    /// Every finding of `rule` in the crate at `tree`: its source files, then its manifest.
    pub fn crate_findings(tree: &SourceTree, files: &[RustFile], rule: &dyn Rule) -> Vec<Finding> {
        let mut found = Self::findings(files, rule);
        let manifest = std::fs::read_to_string(tree.root().join("Cargo.toml")).unwrap_or_default();
        found.extend(rule.manifest_findings(&manifest));
        found
    }

    /// Compares the findings of `rule` in `files` with `allowance`. It touches no file.
    pub fn check(files: &[RustFile], rule: &dyn Rule, allowance: &Allowance) -> Verdict {
        allowance.compare(&Self::findings(files, rule))
    }

    /// Runs `rule` over the crate called `crate_name` of this workspace and fails the test, with
    /// the text of the verdict, when the findings and the allowance file differ.
    pub fn run(crate_name: &str, rule: &dyn Rule) {
        let tree = Workspace::locate().crate_named(crate_name);
        let missing = matches!(
            Allowance::read(tree.root(), rule.name()),
            Err(AllowanceFailure::Missing { .. })
        );
        if missing && std::env::var_os(WRITE_ALLOWANCE).is_some() {
            let report = Self::write_new_file(&tree, crate_name, rule);
            assert!(report.is_empty(), "{report}");
        }
        let judged = Self::judge(&tree, rule);
        assert!(judged.is_ok(), "{}", Self::error_text(&judged));
    }

    /// Runs `rule` over the crate at `tree` and compares it with the crate's allowance file. The
    /// error holds the text of a parse failure, a missing or malformed file, or a verdict that
    /// is not clean.
    pub fn judge(tree: &SourceTree, rule: &dyn Rule) -> Result<(), String> {
        let files = tree.files().map_err(|failure| failure.to_string())?;
        let allowance = Allowance::read(tree.root(), rule.name())
            .map_err(|failure| format!("{}: {failure}", rule.name()))?;
        let verdict = allowance.compare(&Self::crate_findings(tree, &files, rule));
        if verdict.is_clean() {
            Ok(())
        } else {
            Err(verdict.report(rule.name(), allowance.path()))
        }
    }

    /// Writes the allowance file of `rule` for a crate that has none. It returns the text that
    /// fails the test, so the new file is reviewed and the guard rerun without the variable.
    fn write_new_file(tree: &SourceTree, crate_name: &str, rule: &dyn Rule) -> String {
        let found = tree
            .files()
            .map(|files| Self::crate_findings(tree, &files, rule))
            .unwrap_or_default();
        let path = tree.allowance_path(rule.name());
        let text = Allowance::empty(&path).render(rule.name(), crate_name, &found, &|finding| {
            rule.starting_reason(finding)
        });
        let folder_made = path
            .parent()
            .is_none_or(|folder| std::fs::create_dir_all(folder).is_ok());
        let written = folder_made && std::fs::write(&path, text).is_ok();
        assert!(
            written,
            "cannot write the allowance file of {}",
            rule.name()
        );
        format!(
            "{}: wrote {} with {} line(s); review it and rerun without {WRITE_ALLOWANCE}",
            rule.name(),
            path.display(),
            found.len()
        )
    }

    /// The text of a failed judgement, or nothing when it passed.
    fn error_text(judged: &Result<(), String>) -> String {
        judged.clone().err().unwrap_or_default()
    }
}
