//! Runs one rule over one crate and compares it with the crate's allowance file.

use crate::allowance::{Allowance, Verdict};
use crate::file::RustFile;
use crate::rule::{Finding, Rule};
use crate::workspace::Workspace;

/// The environment variable that makes a guard write its allowance file instead of failing.
/// It exists to start a new rule's file; a task that fixes code deletes lines by hand.
pub const WRITE_ALLOWANCE: &str = "CODE_RULES_WRITE_ALLOWANCE";

/// A rule held as a ratchet over one crate.
pub struct Guard;

impl Guard {
    /// Every finding of `rule` in `files`, in file order.
    pub fn findings(files: &[RustFile], rule: &dyn Rule) -> Vec<Finding> {
        files.iter().flat_map(|file| rule.findings(file)).collect()
    }

    /// Compares the findings of `rule` in `files` with `allowance`. It touches no file.
    pub fn check(files: &[RustFile], rule: &dyn Rule, allowance: &Allowance) -> Verdict {
        allowance.compare(&Self::findings(files, rule))
    }

    /// Runs `rule` over the crate called `crate_name` of this workspace and fails the test, with
    /// the text of the verdict, when the findings and the allowance file differ.
    pub fn run(crate_name: &str, rule: &dyn Rule) {
        let tree = Workspace::locate().crate_named(crate_name);
        let files = tree.files();
        assert!(files.is_ok(), "{}", Self::failure_text(&files));
        let files = files.unwrap_or_default();
        let found = Self::findings(&files, rule);
        let read = Allowance::read(tree.root(), rule.name());
        if std::env::var_os(WRITE_ALLOWANCE).is_some() {
            let previous = read
                .clone()
                .unwrap_or_else(|_| Allowance::empty(&tree.allowance_path(rule.name())));
            let text = previous.render(rule.name(), crate_name, &found, &|finding| {
                rule.starting_reason(finding)
            });
            let written = std::fs::write(tree.allowance_path(rule.name()), text);
            assert!(
                written.is_ok(),
                "cannot write the allowance file of {}",
                rule.name()
            );
            return;
        }
        assert!(
            read.is_ok(),
            "{}: {}",
            rule.name(),
            Self::allowance_text(&read)
        );
        let allowance =
            read.unwrap_or_else(|_| Allowance::empty(&tree.allowance_path(rule.name())));
        let verdict = allowance.compare(&found);
        assert!(
            verdict.is_clean(),
            "{}",
            verdict.report(rule.name(), allowance.path())
        );
    }

    /// The text of a parse failure, or nothing when the files parsed.
    fn failure_text(files: &Result<Vec<RustFile>, crate::file::ParseFailure>) -> String {
        match files {
            Ok(_) => String::new(),
            Err(failure) => failure.to_string(),
        }
    }

    /// The text of an allowance failure, or nothing when the file was read.
    fn allowance_text(read: &Result<Allowance, crate::allowance::AllowanceFailure>) -> String {
        match read {
            Ok(_) => String::new(),
            Err(failure) => failure.to_string(),
        }
    }
}
