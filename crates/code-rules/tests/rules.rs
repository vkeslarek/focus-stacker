//! The guards of the workspace. `engine` tests the ratchet on in-memory sources; one module per
//! crate holds that crate's guard tests.

use code_rules::{Allowance, AllowanceFailure, Finding, Guard, Rule, RustFile, Workspace};

/// A rule that reports every function, so the engine tests have findings to compare.
struct EveryFunction;

impl Rule for EveryFunction {
    fn name(&self) -> &str {
        "every_function"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .functions
            .iter()
            .map(|function| Finding::new(file, function.path.clone(), "a function"))
            .collect()
    }
}

/// The ratchet itself, run on in-memory sources.
mod engine {
    use super::*;

    /// One source file of the test crate, parsed.
    fn parsed(path: &str, source: &str) -> Vec<RustFile> {
        vec![RustFile::from_source(path, source).expect("the test source parses")]
    }

    /// A finding the allowance file does not list fails, and the verdict names its file, item
    /// and rule.
    #[test]
    fn an_unlisted_finding_fails_and_names_file_item_and_rule() {
        let files = parsed("src/align/chain.rs", "mod inner { fn solve() {} }");
        let allowance = Allowance::parse("every_function.allow", "").expect("an empty file parses");
        let verdict = Guard::check(&files, &EveryFunction, &allowance);
        assert_eq!(verdict.unlisted.len(), 1);
        assert!(verdict.stale.is_empty());
        let report = verdict.report("every_function", allowance.path());
        assert!(
            report.contains("every_function: src/align/chain.rs inner::solve"),
            "{report}"
        );
    }

    /// A line that no finding matches fails, and the verdict prints the line to delete.
    #[test]
    fn a_stale_line_fails_and_is_printed() {
        let files = parsed("src/a.rs", "fn kept() {}");
        let text = "src/a.rs kept\nsrc/a.rs gone\n";
        let allowance = Allowance::parse("every_function.allow", text).expect("the file parses");
        let verdict = Guard::check(&files, &EveryFunction, &allowance);
        assert!(verdict.unlisted.is_empty());
        assert_eq!(verdict.stale.len(), 1);
        let report = verdict.report("every_function", allowance.path());
        assert!(report.contains("line 2: src/a.rs gone"), "{report}");
    }

    /// An allowance file that does not exist is a failure that names the file.
    #[test]
    fn a_missing_allowance_file_fails_and_is_named() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-crate");
        let failure = Allowance::read(&root, "every_function").expect_err("the file is missing");
        assert!(matches!(failure, AllowanceFailure::Missing { .. }));
        let text = failure.to_string();
        assert!(text.contains("no-such-crate"), "{text}");
        assert!(text.contains("every_function.allow"), "{text}");
    }

    /// A line that is not `<file> <item>` is a failure that prints the line and its number.
    #[test]
    fn a_malformed_allowance_line_fails_and_is_printed() {
        let failure = Allowance::parse("x.allow", "src/a.rs ok\nsrc/a.rs\n")
            .expect_err("the second line has one word");
        assert_eq!(
            failure,
            AllowanceFailure::Malformed {
                path: "x.allow".to_string(),
                number: 2,
                text: "src/a.rs".to_string(),
            }
        );
        let three = Allowance::parse("x.allow", "src/a.rs one two\n").expect_err("three words");
        assert!(three.to_string().contains("src/a.rs one two"));
        let empty_reason = Allowance::parse("x.allow", "src/a.rs one #\n").expect_err("no reason");
        assert!(empty_reason.to_string().contains("line 1"));
    }

    /// A source file that does not parse is a failure that names the file.
    #[test]
    fn a_file_that_does_not_parse_fails_and_is_named() {
        let failure = RustFile::from_source("src/broken.rs", "fn {")
            .err()
            .expect("it does not parse");
        assert_eq!(failure.file, "src/broken.rs");
        assert!(failure.to_string().contains("src/broken.rs"));
    }

    /// Every crate folder under `crates/` is a workspace member and has source files the
    /// guards read, so no crate escapes its guards.
    #[test]
    fn every_workspace_member_is_scanned() {
        let workspace = Workspace::locate();
        assert_eq!(workspace.member_paths().len(), workspace.crates().len());
        let mut members = workspace.member_paths();
        members.sort();
        assert_eq!(members, workspace.crate_folders_on_disk());
        for tree in workspace.crates() {
            let files = tree.files().expect("every source file parses");
            assert!(!files.is_empty(), "{} has no source files", tree.name());
        }
    }
}
