//! The guards of the workspace. `engine` tests the ratchet on in-memory sources; one module per
//! crate holds that crate's guard tests.

use ::code_rules::rules::{
    DocCodeBlocks, FileHeaders, ForbiddenModuleNames, FreeFunctions, LintSuppressions,
    MacroDefinitions, MethodLength, MissingDocs, RuleCatalog,
};
use ::code_rules::{Allowance, AllowanceFailure, Finding, Guard, Rule, RustFile, Workspace};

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

    /// In-memory source files for the engine tests.
    struct Sources;

    impl Sources {
        /// One source file at `path`, parsed.
        fn parsed(path: &str, source: &str) -> Vec<RustFile> {
            vec![RustFile::from_source(path, source).expect("the test source parses")]
        }

        /// A function called `name`, with `attribute` above it, that is `lines` lines long from
        /// its `fn` line to its closing brace.
        fn function_of(attribute: &str, name: &str, lines: usize) -> String {
            let body = "    let _ = 0;\n".repeat(lines - 2);
            format!("{attribute}\nfn {name}() {{\n{body}}}\n")
        }
    }

    /// A finding the allowance file does not list fails, and the verdict names its file, item
    /// and rule.
    #[test]
    fn an_unlisted_finding_fails_and_names_file_item_and_rule() {
        let files = Sources::parsed("src/align/chain.rs", "mod inner { fn solve() {} }");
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
        let files = Sources::parsed("src/a.rs", "fn kept() {}");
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

    /// Every rule runs clean over every workspace member, so a crate added to the workspace (a
    /// fixtures crate) fails until it has its allowance files (GUARD-04).
    #[test]
    fn every_member_is_guarded() {
        let workspace = Workspace::locate();
        let members = workspace.crates();
        assert!(!members.is_empty());
        for tree in &members {
            for rule in RuleCatalog::all() {
                let judged = Guard::judge(tree, rule.as_ref());
                assert!(
                    judged.is_ok(),
                    "{} / {}: {}",
                    tree.name(),
                    rule.name(),
                    judged.clone().err().unwrap_or_default()
                );
            }
        }
    }

    /// Only functions under a test attribute are exempt from the free-function rule: `main` and
    /// an `extern` declaration are findings, a method is not a free function.
    #[test]
    fn only_test_functions_are_exempt_from_the_free_function_rule() {
        let source = "fn main() {}\nfn helper() {}\nextern \"C\" { fn puts(); }\n\
                      #[test] fn plain() {}\n#[gpui_kit::test] fn windowed() {}\n\
                      struct Owner;\nimpl Owner { fn method() {} }\n";
        let files = Sources::parsed("src/main.rs", source);
        let found: Vec<String> = Guard::findings(&files, &FreeFunctions)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["main", "helper", "extern::puts"]);
    }
    /// A function under a test attribute may be 100 lines; any other function may be 60.
    #[test]
    fn a_test_function_is_measured_against_100_lines() {
        let source = [
            Sources::function_of("#[test]", "test_of_100", 100),
            Sources::function_of("#[test]", "test_of_101", 101),
            Sources::function_of("", "plain_of_60", 60),
            Sources::function_of("", "plain_of_61", 61),
            Sources::function_of("#[gpui_kit::test]", "windowed_of_100", 100),
        ]
        .concat();
        let files = Sources::parsed("src/long.rs", &source);
        let found: Vec<String> = Guard::findings(&files, &MethodLength)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["test_of_101", "plain_of_61"]);
    }
    /// `missing_docs` lists an undocumented item, a public field and a variant, and exempts the
    /// methods of a trait `impl`, private fields and anything inside a function body.
    #[test]
    fn missing_docs_lists_items_and_exempts_trait_impls_and_private_fields() {
        let source = "/// Documented.\npub struct Fine { /// Docs.\n pub shown: u8, hidden: u8, pub bare: u8 }\n\
                      enum Kind { First }\nstruct Bare;\nimpl Bare { fn method(&self) {} }\n\
                      impl Default for Bare { fn default() -> Self { Bare } }\n\
                      /// Documented.\nfn outer() { fn inner() {} }\n";
        let files = Sources::parsed("src/a.rs", source);
        let found: Vec<String> = Guard::findings(&files, &MissingDocs)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(
            found,
            vec!["Fine::bare", "Kind", "Kind::First", "Bare", "Bare::method"]
        );
    }

    /// `file_headers` lists a file that does not open with `//!` and passes one that does.
    #[test]
    fn file_headers_lists_a_file_without_a_header() {
        let bare = Sources::parsed("src/bare.rs", "fn a() {}\n");
        let headed = Sources::parsed("src/headed.rs", "//! Header.\nfn a() {}\n");
        assert_eq!(Guard::findings(&bare, &FileHeaders).len(), 1);
        assert!(Guard::findings(&headed, &FileHeaders).is_empty());
    }

    /// `doc_code_blocks` lists a fenced doc block that is not `text` (a bare fence counts as
    /// Rust) and passes a `text` block.
    #[test]
    fn doc_code_blocks_lists_a_fence_that_is_not_text() {
        let source = "/// ```\n/// let a = 1;\n/// ```\nfn a() {}\n\
                      /// ```text\n/// folder -> file\n/// ```\nfn b() {}\n\
                      /// ```rust\n/// let b = 2;\n/// ```\nfn c() {}\n";
        let files = Sources::parsed("src/a.rs", source);
        let found: Vec<String> = Guard::findings(&files, &DocCodeBlocks)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["a", "c"]);
    }
    /// `lint_suppressions` lists every `allow` and `expect` with its lint names, and marks a
    /// file-scope one and `too_many_arguments` as debt that is never permanent.
    #[test]
    fn lint_suppressions_list_each_attribute_with_its_lints() {
        let source = "#![allow(dead_code)]\n\
                      #[allow(clippy::too_many_arguments)]\nfn many() {}\n\
                      #[expect(unused, reason = \"kept\")]\nstruct Kept;\n";
        let files = Sources::parsed("src/a.rs", source);
        let found = Guard::findings(&files, &LintSuppressions);
        let items: Vec<&str> = found.iter().map(|finding| finding.item.as_str()).collect();
        assert_eq!(
            items,
            vec![
                "(file)[dead_code]",
                "many[clippy::too_many_arguments]",
                "Kept[unused]"
            ]
        );
        let reasons: Vec<Option<String>> = found
            .iter()
            .map(|finding| LintSuppressions.starting_reason(finding))
            .collect();
        assert!(
            reasons[0]
                .as_deref()
                .is_some_and(|text| text.starts_with("debt"))
        );
        assert!(
            reasons[1]
                .as_deref()
                .is_some_and(|text| text.starts_with("debt"))
        );
        assert_eq!(reasons[2], None);
    }

    /// `macro_definitions` lists a `macro_rules!` definition and nothing else.
    #[test]
    fn macro_definitions_list_macro_rules() {
        let files = Sources::parsed("src/a.rs", "macro_rules! twice { () => {}; }\nfn a() {}\n");
        let found = Guard::findings(&files, &MacroDefinitions);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].item, "twice");
    }

    /// `forbidden_module_names` lists a file named `utils`, `helpers`, `misc` or `common`
    /// (also as the folder of a `mod.rs`) and an inline module with such a name.
    #[test]
    fn forbidden_module_names_list_files_and_inline_modules() {
        let rule = ForbiddenModuleNames;
        let by_folder = Sources::parsed("tests/common/mod.rs", "");
        let by_stem = Sources::parsed("src/utils.rs", "");
        let fine = Sources::parsed("src/music.rs", "mod helpers { }");
        assert_eq!(Guard::findings(&by_folder, &rule).len(), 1);
        assert_eq!(Guard::findings(&by_stem, &rule).len(), 1);
        let inline = Guard::findings(&fine, &rule);
        assert_eq!(inline.len(), 1);
        assert_eq!(inline[0].item, "helpers");
    }
}

/// The guards of `stacker-core`.
mod stacker_core {
    use super::*;

    /// Every free function of `stacker-core` is listed in its allowance file, and no listed line
    /// is stale.
    #[test]
    fn free_functions() {
        Guard::run("stacker-core", &FreeFunctions);
    }

    /// Every function of `stacker-core` over its length limit is listed in its allowance file, and no listed line is stale.
    #[test]
    fn method_length() {
        Guard::run("stacker-core", &MethodLength);
    }

    /// Every item without a doc comment in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("stacker-core", &MissingDocs);
    }

    /// Every file without a `//!` header in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("stacker-core", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("stacker-core", &DocCodeBlocks);
    }

    /// Every lint suppression in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("stacker-core", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("stacker-core", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("stacker-core", &ForbiddenModuleNames);
    }
}

/// The guards of `ui-kit`.
mod ui_kit {
    use super::*;

    /// Every free function of `ui-kit` is listed in its allowance file, and no listed line is
    /// stale.
    #[test]
    fn free_functions() {
        Guard::run("ui-kit", &FreeFunctions);
    }

    /// Every function of `ui-kit` over its length limit is listed in its allowance file, and no listed line is stale.
    #[test]
    fn method_length() {
        Guard::run("ui-kit", &MethodLength);
    }

    /// Every item without a doc comment in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("ui-kit", &MissingDocs);
    }

    /// Every file without a `//!` header in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("ui-kit", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("ui-kit", &DocCodeBlocks);
    }

    /// Every lint suppression in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("ui-kit", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("ui-kit", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("ui-kit", &ForbiddenModuleNames);
    }
}

/// The guards of `stacker-ui`.
mod stacker_ui {
    use super::*;

    /// Every free function of `stacker-ui` is listed in its allowance file, and no listed line
    /// is stale.
    #[test]
    fn free_functions() {
        Guard::run("stacker-ui", &FreeFunctions);
    }

    /// Every function of `stacker-ui` over its length limit is listed in its allowance file, and no listed line is stale.
    #[test]
    fn method_length() {
        Guard::run("stacker-ui", &MethodLength);
    }

    /// Every item without a doc comment in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("stacker-ui", &MissingDocs);
    }

    /// Every file without a `//!` header in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("stacker-ui", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("stacker-ui", &DocCodeBlocks);
    }

    /// Every lint suppression in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("stacker-ui", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("stacker-ui", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("stacker-ui", &ForbiddenModuleNames);
    }
}

/// The guards of `code-rules` itself.
mod code_rules {
    use super::*;

    /// `code-rules` has no free function at all.
    #[test]
    fn free_functions() {
        Guard::run("code-rules", &FreeFunctions);
    }

    /// No function of `code-rules` is over its length limit.
    #[test]
    fn method_length() {
        Guard::run("code-rules", &MethodLength);
    }

    /// Every item without a doc comment in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("code-rules", &MissingDocs);
    }

    /// Every file without a `//!` header in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("code-rules", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("code-rules", &DocCodeBlocks);
    }

    /// Every lint suppression in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("code-rules", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("code-rules", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("code-rules", &ForbiddenModuleNames);
    }
}
