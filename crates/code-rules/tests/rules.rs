//! The guards of the workspace. `engine` tests the ratchet on in-memory sources; one module per
//! crate holds that crate's guard tests.

use ::code_rules::rules::{
    ArchitectureDocument, CrateHeader, CrateIndex, DependencyArrows, DocCodeBlocks, FileHeaders,
    FlowOrder, ForbiddenModuleNames, FreeFunctions, ImplLocation, LintSuppressions,
    MacroDefinitions, MethodLength, MissingDocs, Names, PanicsInProduction, RuleCatalog,
    SingleImplementerTraits, TestPins, TestTargets, UnsafeSites,
};
use std::collections::BTreeMap;

use ::code_rules::{
    Allowance, AllowanceFailure, Finding, Glossary, Guard, Line, Rule, RustFile, Workspace,
};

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

        /// The assertion signatures of `source`, which is wrapped in a test function.
        fn assertions_of(source: &str) -> Vec<String> {
            let wrapped = format!("#[test]\nfn pinned() {{ {source} }}\n");
            TestPins::from_files(Sources::parsed("tests/a.rs", &wrapped)).assertions()
        }
    }

    /// A target that reads real photos fails unless its `[[test]]` table requires `real-data`; a
    /// table that requires it without reading real photos fails; and only `real_*` targets may
    /// name the real-photo fixtures.
    #[test]
    fn real_data_targets_and_features_agree() {
        let manifest = "[[test]]\nname = \"real_gated\"\nrequired-features = [\"real-data\"]\n\n\
                        [[test]]\nname = \"real_open\"\n\n\
                        [[test]]\nname = \"idle\"\nrequired-features = [\"real-data\"]\n";
        // Spelled in two parts, so this target does not itself read the folder name.
        let marker = ["image", "tests"].join("_");
        let fixture = ["Real", "ImageSet"].join("");
        let reading = format!("let folder = \"{marker}\";");
        let sources = vec![
            ("real_gated".to_string(), reading.clone()),
            ("real_open".to_string(), reading.clone()),
            ("absent".to_string(), reading),
            ("idle".to_string(), "let x = 1;".to_string()),
            ("light".to_string(), "let x = 1;".to_string()),
            ("fixture_user".to_string(), format!("{fixture}::open();")),
        ];
        let problems = TestTargets::real_data_problems(manifest, &sources);
        assert_eq!(problems.len(), 5, "{problems:?}");
        assert!(problems[0].contains("`real_open`"), "{problems:?}");
        assert!(problems[1].contains("`absent`"), "{problems:?}");
        assert!(problems[2].contains("`idle`") && problems[2].contains("reads no real photo"));
        assert!(problems[3].contains("`fixture_user`") && problems[3].contains("needs"));
        assert!(
            problems[4].contains("only a `real_*` target"),
            "{problems:?}"
        );
    }

    /// A gate on a test is flagged where it sits outside its scope, and an allowed one inside its
    /// scope is not.
    #[test]
    fn a_gate_outside_its_scope_is_misplaced() {
        let source = "#![cfg(feature = \"real-data\")]\n#[cfg(feature = \"testkit\")]\nmod testkit {}\n\
                      #[cfg(feature = \"testkit\")]\nmod other { #[test] fn a() {} }\n";
        let inside = Sources::parsed("tests/real_data/main.rs", source);
        let pins = TestPins::from_crate_files("stacker-core", inside);
        assert_eq!(
            pins.misplaced_gates(),
            vec!["tests/real_data/main.rs other[feature=\"testkit\"]"]
        );
        let outside = Sources::parsed("tests/a.rs", "#![cfg(feature = \"real-data\")]\n");
        let pins = TestPins::from_crate_files("stacker-core", outside);
        assert_eq!(pins.misplaced_gates().len(), 1);
        let fixtures = Sources::parsed("tests/a.rs", "#![cfg(feature = \"fixtures\")]\n");
        assert!(
            TestPins::from_crate_files("stacker-ui", fixtures)
                .misplaced_gates()
                .is_empty()
        );
        let misplaced = Sources::parsed("tests/a.rs", "#![cfg(feature = \"fixtures\")]\n");
        assert_eq!(
            TestPins::from_crate_files("ui-kit", misplaced)
                .misplaced_gates()
                .len(),
            1
        );
    }

    /// A `cfg` on a statement in a test, and a `cfg_attr` that gates or ignores a test, are seen.
    #[test]
    fn statement_and_conditional_attribute_gates_are_seen() {
        let source = "#[test]\nfn a() {\n    #[cfg(windows)]\n    let _x = 1;\n}\n\
                      #[cfg_attr(windows, ignore)]\n#[test]\nfn b() {}\n\
                      #[cfg_attr(unix, should_panic)]\n#[test]\nfn c() {}\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", source));
        assert_eq!(
            pins.gated(),
            vec![
                "tests/a.rs a[windows]",
                "tests/a.rs b[windows]",
                "tests/a.rs c[unix]",
            ]
        );
        assert_eq!(pins.disabled(), vec!["tests/a.rs b[ignore]"]);
    }

    /// A `cfg` or `ignore` applied by a nested `cfg_attr` is seen, and so is the `cfg!` macro in
    /// test code.
    #[test]
    fn nested_conditional_attributes_and_the_cfg_macro_are_seen() {
        let source = "#[cfg_attr(test, cfg(windows))]\n#[test]\nfn a() {}\n\
                      #[cfg_attr(test, cfg_attr(unix, ignore))]\n#[test]\nfn b() {}\n\
                      #[cfg_attr(test, cfg(any()))]\n#[test]\nfn c() {}\n\
                      #[test]\nfn d() { if cfg!(windows) { return; } }\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", source));
        assert_eq!(
            pins.gated(),
            vec![
                "tests/a.rs a[windows]",
                "tests/a.rs b[unix]",
                "tests/a.rs c[any()]",
                "tests/a.rs d[windows]",
            ]
        );
        assert_eq!(
            pins.disabled(),
            vec!["tests/a.rs b[ignore]", "tests/a.rs c[cfg_any]"]
        );
    }

    /// A test constant of type `&'static str` is pinned as `&str`, and a baseline line written
    /// with the lifetime is read the same way.
    #[test]
    fn a_static_reference_in_a_constant_is_normalised() {
        let source = "const NAME: &'static str = \"stack\";\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", source));
        assert_eq!(pins.constants(), vec!["&str \"stack\""]);
        let baseline = vec!["&'staticstr \"stack\"".to_string()];
        assert_eq!(
            TestPins::normalised_constants(baseline),
            vec!["&str \"stack\""]
        );
    }

    /// A retired reason that is not `renamed to`, `split into` or `removed:` fails.
    #[test]
    fn a_retired_reason_needs_a_known_start() {
        let retired = vec![
            "a  # renamed to b (words)".to_string(),
            "c  # split into d, e (long)".to_string(),
            "f  # removed: duplicate of g".to_string(),
            "h  # because".to_string(),
            "i".to_string(),
        ];
        assert_eq!(
            TestPins::malformed_reasons(&retired),
            vec!["h  # because", "i"]
        );
    }

    /// A source file that does not parse makes `TestPins::of` fail instead of hiding its tests.
    #[test]
    fn a_file_that_does_not_parse_fails_the_pins() {
        let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("code-rules-parse-{}", std::process::id()));
        let tests = root.join("crates").join("sample").join("tests");
        std::fs::create_dir_all(&tests).expect("the folder is created");
        std::fs::write(tests.join("broken.rs"), "fn (((").expect("the file is written");
        let result = TestPins::of(&Workspace::at(root.clone()), "sample");
        std::fs::remove_dir_all(&root).expect("the folder is removed");
        assert!(result.is_err(), "a file that does not parse must fail");
    }

    /// `required-features` on a target other than a `real_*` one with only `real-data`, and a
    /// manifest that keeps a target from running, are problems.
    #[test]
    fn manifest_settings_that_stop_a_target_are_problems() {
        let clean = "[package]\nname = \"a\"\n[[test]]\nname = \"real_x\"\n\
                     required-features = [\"real-data\"]\n[[test]]\nname = \"plain\"\n";
        assert!(TestTargets::manifest_problems(clean).is_empty());
        let with_comments = "[package]\nautotests = true # the default\n[[test]]\nname = \"real_x\" # heavy\n\
                         required-features = [\"real-data\"] # the photos\n";
        assert!(TestTargets::manifest_problems(with_comments).is_empty());
        let hidden = "[package]\nautotests = false\n[[test]]\nname = \"plain\"\n\
                      required-features = [\"fixtures\"]\n\
                      [[test]]\nname = \"real_y\"\nrequired-features = [\"real-data\", \"x\"]\n\
                      [[test]]\nname = \"off\"\ntest = false\nharness = false\n";
        let problems = TestTargets::manifest_problems(hidden);
        assert_eq!(problems.len(), 5, "{problems:?}");
    }

    /// The folder name is found whatever its case.
    #[test]
    fn the_real_image_folder_is_found_in_any_case() {
        let marker = ["Image", "Tests"].join("_");
        let sources = vec![("a".to_string(), format!("let folder = \"{marker}\";"))];
        let problems = TestTargets::real_data_problems("", &sources);
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    /// A retired test whose successor is not a current, pinned test fails; a rename and a split
    /// with pinned successors pass.
    #[test]
    fn a_retired_test_without_a_pinned_successor_fails() {
        let retired = vec![
            "old_name  # renamed to new_name (whole words)".to_string(),
            "big  # split into part_one, part_two (the test was long)".to_string(),
        ];
        let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let current = names(&["new_name", "part_one", "part_two"]);
        let pinned = names(&["old_name", "big", "new_name", "part_one", "part_two"]);
        assert!(TestPins::unpinned_successors(&retired, &pinned, &current).is_empty());
        let unpinned = names(&["old_name", "big", "new_name", "part_one"]);
        let problems = TestPins::unpinned_successors(&retired, &unpinned, &current);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("part_two"), "{problems:?}");
        let gone = names(&["new_name", "part_one"]);
        let problems = TestPins::unpinned_successors(&retired, &pinned, &gone);
        assert!(problems[0].contains("part_two") && problems[0].contains("not a current test"));
    }

    /// Writing pin files refuses to drop a pinned line, and writes nothing.
    #[test]
    fn writing_pin_files_refuses_to_lose_a_line() {
        let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("code-rules-pins-{}", std::process::id()));
        let pins_folder = folder.join("code-rules");
        std::fs::create_dir_all(&pins_folder).expect("the folder is created");
        std::fs::write(pins_folder.join("tests.txt"), "# tests.txt\nkept\nlost\n")
            .expect("the pin file is written");
        let kept = "#[test]\nfn kept() {}\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", kept));
        let refused = pins
            .write_pin_files(&folder)
            .expect_err("a line would be lost");
        assert!(refused.contains("lost"), "{refused}");
        let text = std::fs::read_to_string(pins_folder.join("tests.txt")).expect("the file stays");
        assert!(text.contains("lost"));
        std::fs::write(
            pins_folder.join("retired.txt"),
            "lost  # renamed to kept (x)\n",
        )
        .expect("the retired file is written");
        assert!(
            pins.write_pin_files(&folder).is_ok(),
            "a retired name may go"
        );
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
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

    /// `missing_docs` lists an undocumented named field of an enum variant and passes a
    /// documented one.
    #[test]
    fn missing_docs_lists_the_named_fields_of_variants() {
        let source = "/// Documented.\nenum Kind { /// Docs.\n Shape { /// Docs.\n width: u8, height: u8 }, /// Docs.\n Plain(u8) }\n";
        let files = Sources::parsed("src/a.rs", source);
        let found: Vec<String> = Guard::findings(&files, &MissingDocs)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["Kind::Shape::height"]);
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

    /// A fence of tildes, and a fence inside a block doc comment (one attribute with several
    /// lines), are read like a backtick fence.
    #[test]
    fn doc_code_blocks_read_tilde_fences_and_block_comments() {
        let source = "/// ~~~\n/// let a = 1;\n/// ~~~\nfn a() {}\n\
                      /// ~~~text\n/// plain\n/// ~~~\nfn b() {}\n\
                      /**\n```\nlet c = 3;\n```\n*/\nfn c() {}\n\
                      /// ```text\n/// ~~~\n/// ```\nfn d() {}\n";
        let files = Sources::parsed("src/a.rs", source);
        let found: Vec<String> = Guard::findings(&files, &DocCodeBlocks)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["a", "c"]);
    }

    /// An `allow` or `expect` inside `cfg_attr` is a suppression like any other.
    #[test]
    fn lint_suppressions_see_through_cfg_attribute() {
        let source = "#![cfg_attr(feature = \"x\", expect(unused, reason = \"kept\"))]\n\
                      #[cfg_attr(test, allow(dead_code))]\nfn a() {}\n";
        let files = Sources::parsed("src/a.rs", source);
        let found: Vec<String> = Guard::findings(&files, &LintSuppressions)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["(file)[unused]", "a[dead_code]"]);
    }

    /// A manifest with `proc-macro = true` is a finding of `macro_definitions`; any other is not.
    #[test]
    fn macro_definitions_list_a_proc_macro_manifest() {
        let rule = MacroDefinitions;
        let proc_macro = rule.manifest_findings("[lib]\nproc-macro = true # generates code\n");
        assert_eq!(proc_macro.len(), 1);
        assert_eq!(proc_macro[0].file, "Cargo.toml");
        assert!(
            rule.manifest_findings("[lib]\nproc-macro = false\n")
                .is_empty()
        );
        assert!(
            rule.manifest_findings("[package]\nname = \"a\"\n")
                .is_empty()
        );
    }

    /// A finding that occurs twice needs two lines; one line leaves one finding unlisted.
    #[test]
    fn a_finding_twice_needs_two_lines() {
        let files = Sources::parsed(
            "src/a.rs",
            "mod one { fn same() {} }\nmod one { fn same() {} }",
        );
        let one = Allowance::parse("x.allow", "src/a.rs one::same\n").expect("parses");
        let verdict = Guard::check(&files, &EveryFunction, &one);
        assert_eq!(verdict.unlisted.len(), 1);
        assert!(verdict.stale.is_empty());
        let two = Allowance::parse("x.allow", "src/a.rs one::same\nsrc/a.rs one::same\n")
            .expect("parses");
        assert!(Guard::check(&files, &EveryFunction, &two).is_clean());
    }

    /// A line with no reason, or a reason that starts with `debt`, is open debt; any other
    /// reason makes it a permanent exception.
    #[test]
    fn a_reason_starting_with_debt_is_open_debt() {
        let text = "src/a.rs one\nsrc/a.rs two # debt: close it\nsrc/a.rs three # language: main\n";
        let allowance = Allowance::parse("x.allow", text).expect("parses");
        let open: Vec<&str> = allowance
            .open_debt()
            .iter()
            .map(|line| line.item.as_str())
            .collect();
        assert_eq!(open, vec!["one", "two"]);
    }

    /// A reason that starts with `Debt` in any case is open debt too.
    #[test]
    fn a_reason_starting_with_capital_debt_is_open_debt() {
        let text = "src/a.rs one # Debt: close it\nsrc/a.rs two # DEBT: close it\nsrc/a.rs three # debtor is a word\n";
        let allowance = Allowance::parse("x.allow", text).expect("parses");
        assert_eq!(allowance.open_debt().len(), 3);
    }

    /// Comment lines and blank lines are skipped, and a reason is read after the first `#`.
    #[test]
    fn comments_blank_lines_and_reasons_parse() {
        let text = "# free_functions - stacker-core\n\n  # indented comment\nsrc/a.rs main  # language: starts at main\nsrc/b.rs run\n";
        let allowance = Allowance::parse("x.allow", text).expect("parses");
        assert_eq!(allowance.lines().len(), 2);
        assert_eq!(allowance.lines()[0].number, 4);
        assert_eq!(
            allowance.lines()[0].reason.as_deref(),
            Some("language: starts at main")
        );
        assert_eq!(allowance.lines()[1].reason, None);
    }

    /// A `main.rs` or `mod.rs` takes its folder's name, so `common/main.rs` is forbidden and
    /// `src/main.rs` is not.
    #[test]
    fn a_forbidden_name_is_taken_from_the_folder_of_a_main_file() {
        let rule = ForbiddenModuleNames;
        let forbidden = Sources::parsed("tests/common/main.rs", "");
        let fine = Sources::parsed("src/main.rs", "");
        assert_eq!(Guard::findings(&forbidden, &rule).len(), 1);
        assert!(Guard::findings(&fine, &rule).is_empty());
    }

    /// A trait's methods are not free functions; its undocumented methods need docs while the
    /// methods of a trait `impl` do not.
    #[test]
    fn trait_and_trait_impl_methods_are_owned() {
        let source = "/// A trait.\ntrait Shape { fn area(&self) -> u8; fn name(&self) -> u8 { 1 } }\n\
                      struct Square;\nimpl Shape for Square { fn area(&self) -> u8 { 4 } }\n";
        let files = Sources::parsed("src/a.rs", source);
        assert!(Guard::findings(&files, &FreeFunctions).is_empty());
        let undocumented: Vec<String> = Guard::findings(&files, &MissingDocs)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(undocumented, vec!["Shape::area", "Shape::name", "Square"]);
    }

    /// A declaration without a body (a trait method, an `extern` function) has no length to
    /// measure, so `method_length` never lists it.
    #[test]
    fn a_bodiless_declaration_is_never_too_long() {
        let source = "trait Shape {\n    fn area(\n        &self,\n    ) -> u8;\n}\n\
                      extern \"C\" {\n    fn puts(\n        text: u8,\n    );\n}\n";
        let files = Sources::parsed("src/a.rs", source);
        assert!(Guard::findings(&files, &MethodLength).is_empty());
    }

    /// `panics_in_production` lists `unwrap`, `expect` and `panic!` (also inside the arguments
    /// of a macro), and exempts test code, `tests/` files and `build.rs`.
    #[test]
    fn panics_in_production_lists_unwrap_expect_and_panic_outside_test_code() {
        let source = "struct Run;\nimpl Run {\n    fn go(&self, x: Option<u8>) -> u8 {\n        \
                      if x.is_none() { panic!(\"no\"); }\n        println!(\"{}\", x.expect(\"set\"));\n        \
                      x.unwrap()\n    }\n}\n#[test]\nfn plain() { Some(1).unwrap(); }\n\
                      #[cfg(test)]\nmod tests { fn helper() { Some(1).unwrap(); } }\n";
        let files = Sources::parsed("src/run.rs", source);
        let found: Vec<String> = Guard::findings(&files, &PanicsInProduction)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(
            found,
            vec!["Run::go[panic]", "Run::go[expect]", "Run::go[unwrap]"]
        );
        let in_tests = Sources::parsed("tests/run.rs", "fn helper() { Some(1).unwrap(); }");
        let in_build = Sources::parsed("build.rs", "fn main() { Some(1).unwrap(); }");
        assert!(Guard::findings(&in_tests, &PanicsInProduction).is_empty());
        assert!(Guard::findings(&in_build, &PanicsInProduction).is_empty());
    }

    /// `unsafe_sites` lists an `unsafe` block, function, impl and trait and an `extern` block,
    /// and exempts the four named files.
    #[test]
    fn unsafe_sites_list_every_kind_and_exempt_the_named_files() {
        let source = "unsafe fn raw() {}\nunsafe trait Marker {}\nstruct Handle;\n\
                      unsafe impl Marker for Handle {}\nextern \"C\" { }\n\
                      fn call() { unsafe { raw() } }\n";
        let files = Sources::parsed("src/io/raw.rs", source);
        let found: Vec<String> = Guard::findings(&files, &UnsafeSites)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(
            found,
            vec![
                "raw[unsafe_fn]",
                "Marker[unsafe_trait]",
                "Handle[unsafe_impl]",
                "(file)[extern_block]",
                "call[unsafe_block]"
            ]
        );
        for named in UnsafeSites::NAMED_FILES {
            let exempt = Sources::parsed(named, source);
            assert!(Guard::findings(&exempt, &UnsafeSites).is_empty(), "{named}");
        }
    }

    /// `impl_location` lists an inherent `impl` outside the file of its type and outside the
    /// directory that file opens; trait impls and impls next to the type are fine.
    #[test]
    fn impl_location_lists_an_impl_away_from_its_type() {
        let mut files = Sources::parsed("src/fusion/pmax.rs", "/// P.\npub struct Params;\n");
        files.extend(Sources::parsed(
            "src/fusion/pmax/extra.rs",
            "impl Params { fn near() {} }",
        ));
        files.extend(Sources::parsed("src/stack/settings.rs", "impl Params { fn far() {} }\nimpl Default for Params { fn default() -> Self { Params } }"));
        files.extend(Sources::parsed(
            "src/fusion/mod.rs",
            "struct Level;\nimpl Level {}",
        ));
        files.extend(Sources::parsed("src/fusion/level/more.rs", "impl Level {}"));
        files.extend(Sources::parsed("src/other.rs", "impl Level {}"));
        let found: Vec<(String, String)> = Guard::findings(&files, &ImplLocation)
            .into_iter()
            .map(|finding| (finding.file, finding.item))
            .collect();
        assert_eq!(
            found,
            vec![
                ("src/stack/settings.rs".to_string(), "Params".to_string()),
                ("src/other.rs".to_string(), "Level".to_string())
            ]
        );
    }

    /// `single_implementer_traits` lists a trait with no or one `impl Trait for` block and passes
    /// one with two.
    #[test]
    fn single_implementer_traits_list_traits_with_fewer_than_two_implementers() {
        let source = "trait Alone {}\ntrait Once {}\ntrait Twice {}\nstruct A;\nstruct B;\n\
                      impl Once for A {}\nimpl Twice for A {}\nimpl Twice for B {}\n";
        let files = Sources::parsed("src/a.rs", source);
        let found: Vec<String> = Guard::findings(&files, &SingleImplementerTraits)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(found, vec!["Alone", "Once"]);
    }

    /// `names` splits identifiers into lowercase words (snake case, camel case, runs of capitals,
    /// digits and number types dropped) and lists the ones outside the allowed words.
    #[test]
    fn names_lists_declared_identifiers_with_unknown_words() {
        assert_eq!(Names::words_of("BGRAImage"), vec!["bgra", "image"]);
        assert_eq!(Names::words_of("to_f32_rgb16"), vec!["to", "rgb"]);
        assert_eq!(Names::words_of("MAXIMUM_LINES"), vec!["maximum", "lines"]);
        let source = "struct Frame { img: u8, width: u8 }\n\
                      fn scale(dir: u8, count: u8) { let (a, b) = (1, 2); let _ = |res: u8| res; }\n\
                      impl std::fmt::Debug for Frame { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { Ok(()) } }\n";
        let files = Sources::parsed("src/a.rs", source);
        let rule = Names::from_words(&["frame", "width", "scale", "count", "debug"]);
        let found: Vec<String> = Guard::findings(&files, &rule)
            .into_iter()
            .map(|finding| finding.item)
            .collect();
        assert_eq!(
            found,
            vec![
                "Frame::img",
                "scale::dir",
                "scale::a",
                "scale::b",
                "scale::res",
                "Frame::fmt::f"
            ]
        );
        // Camel-case words whose join is an allowed word are that word: `LibRaw` is `libraw`.
        let library_rule = Names::from_words(&["libraw", "opencv", "raw", "open", "mat"]);
        assert!(library_rule.unknown_words("LibRaw").is_empty());
        assert!(library_rule.unknown_words("OpenCvMat").is_empty());
        assert_eq!(library_rule.unknown_words("LibMat"), vec!["lib"]);
    }

    /// Every rule has a guard test and an allowance file for every workspace member, so no rule
    /// skips a crate.
    #[test]
    fn every_rule_has_a_guard_for_every_crate() {
        let rules = RuleCatalog::all();
        assert_eq!(rules.len(), 13);
        let source = include_str!("rules.rs");
        for tree in Workspace::locate().crates() {
            let module = format!("mod {} {{", tree.name().replace('-', "_"));
            let start = source.find(&module);
            assert!(start.is_some(), "no guard module for {}", tree.name());
            let body = &source[start.unwrap_or(0)..];
            let body = &body[..body.find("\n}\n").unwrap_or(body.len())];
            for rule in &rules {
                let test = format!("fn {}()", rule.name());
                assert!(body.contains(&test), "{} has no `{test}`", tree.name());
                assert!(
                    tree.allowance_path(rule.name()).is_file(),
                    "{} has no allowance file for {}",
                    tree.name(),
                    rule.name()
                );
            }
        }
    }

    /// Deleting an assertion leaves a pinned signature without a match.
    #[test]
    fn a_deleted_assertion_fails() {
        let baseline = Sources::assertions_of("assert!(x < 0.5); assert_eq!(y, 2);");
        let current = Sources::assertions_of("assert!(x < 0.5);");
        assert_eq!(TestPins::missing(&baseline, &current), vec!["assert_eq||2"]);
    }

    /// Changing a tolerance or a comparison changes the signature, so the pin fails.
    #[test]
    fn a_changed_literal_fails() {
        let baseline = Sources::assertions_of("assert!(error < 0.5); assert!(count == -3);");
        let looser = Sources::assertions_of("assert!(error < 0.6); assert!(count == -3);");
        assert_eq!(TestPins::missing(&baseline, &looser), vec!["assert|<|0.5"]);
        let flipped = Sources::assertions_of("assert!(error > 0.5); assert!(count == -3);");
        assert_eq!(TestPins::missing(&baseline, &flipped), vec!["assert|<|0.5"]);
    }

    /// Renaming a function or variable inside an assertion keeps its signature; so does moving
    /// the assertion to another function.
    #[test]
    fn a_renamed_call_inside_an_assertion_passes() {
        let baseline =
            Sources::assertions_of("assert_eq!(shift(a, 1), 2.5); assert!(m.len() >= 4);");
        let renamed =
            Sources::assertions_of("assert_eq!(offset(first, 1), 2.5); assert!(n.count() >= 4);");
        assert!(TestPins::missing(&baseline, &renamed).is_empty());
    }

    /// Putting a `!` in front of an assertion's condition changes its signature.
    #[test]
    fn a_negated_assertion_fails() {
        let baseline = Sources::assertions_of("assert!(frame.is_empty()); assert!(a && !b);");
        let negated = Sources::assertions_of("assert!(!frame.is_empty()); assert!(a && !b);");
        assert_eq!(TestPins::missing(&baseline, &negated), vec!["assert||"]);
        let macro_bang = Sources::assertions_of("assert!(matches!(x, Some(_)));");
        assert_eq!(macro_bang, vec!["assert||"]);
        let logic = Sources::assertions_of("assert!(a || b); assert!(!ready && true);");
        assert_eq!(logic, vec!["assert|! &&|true", "assert||||"]);
    }

    /// Changing the expected string, character or boolean of an assertion changes its signature.
    #[test]
    fn a_changed_expected_string_fails() {
        let baseline =
            Sources::assertions_of("assert_eq!(name, \"stack\"); assert_eq!(c, 'x', \"{c}\");");
        let edited =
            Sources::assertions_of("assert_eq!(name, \"stacks\"); assert_eq!(c, 'x', \"{c}\");");
        assert_eq!(
            TestPins::missing(&baseline, &edited),
            vec!["assert_eq||\"stack\""]
        );
        let flipped =
            Sources::assertions_of("assert_eq!(done, true); assert_eq!(c, 'y', \"{c}\");");
        let original =
            Sources::assertions_of("assert_eq!(done, false); assert_eq!(c, 'y', \"{c}\");");
        assert_eq!(
            TestPins::missing(&original, &flipped),
            vec!["assert_eq||false"]
        );
    }

    /// A call to an `assert_*` function or method in test code is an assertion; the same call
    /// outside test code is not.
    #[test]
    fn a_call_to_an_assert_helper_is_an_assertion() {
        let calls = Sources::assertions_of(
            "assert_matches(&solved, &truth, 1e-6); Fit::assert_close(a, 2.5);",
        );
        assert_eq!(calls, vec!["assert_close||2.5", "assert_matches||1e-6"]);
        let method = Sources::assertions_of("checker.assert_within(a, 0.5); other(a);");
        assert_eq!(method, vec!["assert_within||0.5"]);
        let production = Sources::parsed("src/a.rs", "fn run() { assert_matches(a, 1e-6); }");
        assert!(TestPins::from_files(production).assertions().is_empty());
    }

    /// Every constant and static of test code is pinned by its type and value, whatever the
    /// type is.
    #[test]
    fn every_test_constant_is_pinned_by_type_and_value() {
        let source = "const SIZE: u32 = 64;\nconst NAME: &str = \"stack\";\n\
                      static GRID: [u8; 2] = [1, 2];\nstruct Run;\n\
                      impl Run { const LIMIT: f32 = 0.5; }\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", source));
        assert_eq!(
            pins.constants(),
            vec!["&str \"stack\"", "[u8;2] [1,2]", "f32 0.5", "u32 64"]
        );
        let production = Sources::parsed("src/a.rs", "const SIZE: u32 = 64;");
        assert!(TestPins::from_files(production).constants().is_empty());
    }

    /// The files under `src/testkit/` are test code for the pins, and only for the pins.
    #[test]
    fn the_testkit_counts_as_test_code_for_the_pins() {
        assert!(RustFile::is_testkit_path("src/testkit/mod.rs"));
        assert!(RustFile::is_testkit_path("src/testkit.rs"));
        assert!(!RustFile::is_testkit_path("src/testkits.rs"));
        let source = "const SIZE: u32 = 64;\nfn check(a: u8) { assert_eq!(a, 1); }\n";
        let marked = RustFile::from_source_marked("src/testkit/mod.rs", source, true)
            .expect("the test source parses");
        let pins = TestPins::from_files(vec![marked]);
        assert_eq!(pins.assertions(), vec!["assert_eq||1"]);
        assert_eq!(pins.constants(), vec!["u32 64"]);
        let plain = Sources::parsed("src/testkit/mod.rs", source);
        assert!(TestPins::from_files(plain).assertions().is_empty());
    }

    /// A `cfg` on a test function, a test module or a test file that is not on the allow-list is
    /// flagged; the allowed ones and a `cfg` on production code are not.
    #[test]
    fn a_cfg_that_can_compile_a_test_out_is_flagged() {
        let source = "#![cfg(feature = \"slow\")]\n\
                      #[cfg(test)]\nmod tests { #[test] fn a() {} }\n\
                      #[cfg(target_os = \"linux\")]\n#[test]\nfn b() {}\n\
                      #[cfg(feature = \"real-data\")]\n#[test]\nfn c() {}\n\
                      #[cfg(windows)]\n#[test]\nfn d() {}\n\
                      #[cfg(all(test, unix))]\nmod inner { }\n\
                      #[cfg(unix)]\nfn production() {}\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", source));
        assert_eq!(
            pins.gated(),
            vec![
                "tests/a.rs (file)[feature=\"slow\"]",
                "tests/a.rs d[windows]",
                "tests/a.rs inner[all(test,unix)]",
            ]
        );
        let outside = Sources::parsed("src/a.rs", "#[cfg(windows)]\nfn production() {}\n");
        assert!(TestPins::from_files(outside).gated().is_empty());
    }

    /// A `should_panic` test is pinned with its expected text, so removing it fails.
    #[test]
    fn should_panic_is_pinned() {
        let with = "#[test]\n#[should_panic(expected = \"boom\")]\nfn explodes() {}\n\
                    #[test]\n#[should_panic]\nfn plain() {}\n";
        let pins = TestPins::from_files(Sources::parsed("tests/a.rs", with));
        assert_eq!(
            pins.assertions(),
            vec![
                "should_panic|explodes|should_panic(expected=\"boom\")",
                "should_panic|plain|should_panic",
            ]
        );
        let without = Sources::parsed(
            "tests/a.rs",
            "#[test]\nfn explodes() {}\n#[test]\nfn plain() {}\n",
        );
        let lost = TestPins::missing(
            &pins.assertions(),
            &TestPins::from_files(without).assertions(),
        );
        assert_eq!(lost.len(), 2);
    }

    /// A name pinned twice must occur twice.
    #[test]
    fn a_name_pinned_twice_must_occur_twice() {
        let twice = vec!["same".to_string(), "same".to_string()];
        let once = vec!["same".to_string()];
        assert_eq!(TestPins::missing(&twice, &once), vec!["same"]);
        assert!(TestPins::missing(&once, &twice).is_empty());
    }

    /// A target that is not listed fails and is named; so does a listed name with no target.
    #[test]
    fn an_unlisted_target_fails_and_is_named() {
        let listed = vec!["alpha".to_string(), "gone".to_string()];
        let found = vec!["alpha".to_string(), "beta".to_string()];
        let text = TestTargets::compare(&listed, &found).expect_err("the sets differ");
        assert!(
            text.contains("target `beta` is not in targets.txt"),
            "{text}"
        );
        assert!(
            text.contains("lists `gone` but no such target exists"),
            "{text}"
        );
        assert!(TestTargets::compare(&found, &found).is_ok());
    }

    /// The `[[test]]` tables of a manifest are targets too.
    #[test]
    fn manifest_test_tables_are_targets() {
        let manifest = "[package]\nname = \"a\"\n[[test]]\nname = \"real_data\"\npath = \"x.rs\"\n[dependencies]\n";
        assert_eq!(TestTargets::declared_in(manifest), vec!["real_data"]);
    }

    /// A renamed dependency (`package = ".."`), a dotted key and a dependency table are read as
    /// the workspace crate they name; the self-arrow of `stacker-core` is a row of the table.
    #[test]
    fn the_arrow_parser_reads_renames_dotted_keys_and_tables() {
        let members = vec![
            "ui-kit".to_string(),
            "stacker-core".to_string(),
            "stacker-core-fixtures".to_string(),
        ];
        let manifest = "[dependencies]\nkit = { package = \"ui-kit\", path = \"../ui-kit\" }\n\
                        stacker-core.workspace = true\n\
                        [dev-dependencies]\nui-kit.path = \"../ui-kit\"\n\
                        core = { path = \"../stacker-core\", package = \"stacker-core\" }\n\
                        [dev-dependencies.fixtures]\npackage = \"stacker-core-fixtures\"\n\
                        path = \"../fixtures\"\n";
        let declared = DependencyArrows::declared_in(manifest, &members);
        let names =
            |set: &std::collections::BTreeSet<String>| set.iter().cloned().collect::<Vec<String>>();
        assert_eq!(
            names(&declared.dependencies),
            vec!["stacker-core", "ui-kit"]
        );
        assert_eq!(
            names(&declared.development),
            vec!["stacker-core", "stacker-core-fixtures", "ui-kit"]
        );
        let own = "[dev-dependencies]\nstacker-core = { path = \".\", features = [\"testkit\"] }\n\
                   stacker-core-fixtures = { path = \"../stacker-core-fixtures\" }\n";
        let own_arrows = DependencyArrows::declared_in(own, &members);
        assert!(DependencyArrows::compare("stacker-core", &own_arrows).is_ok());
        let unlisted = DependencyArrows::declared_in(
            "[dev-dependencies]\nui-kit.path = \"../ui-kit\"\n",
            &members,
        );
        let text = DependencyArrows::compare("stacker-core", &unlisted).expect_err("not drawn");
        assert!(
            text.contains("stacker-core -> ui-kit (dev-dependency)"),
            "{text}"
        );
        assert!(
            text.contains("stacker-core -> stacker-core (dev-dependency) is in the design"),
            "{text}"
        );
    }

    /// A dependency of one workspace crate on another that the table does not draw fails, and
    /// the text names both crates; so does a drawn arrow the manifest lacks.
    #[test]
    fn an_unlisted_internal_dependency_fails_and_names_both_crates() {
        let members = vec!["ui-kit".to_string(), "stacker-core".to_string()];
        let manifest = "[dependencies]\nstacker-core = { path = \"../stacker-core\" }\nsyn = \"2\"\n\
                        [dev-dependencies]\nstacker-core = { path = \"../stacker-core\" }\n";
        let declared = DependencyArrows::declared_in(manifest, &members);
        let text = DependencyArrows::compare("ui-kit", &declared).expect_err("an arrow is added");
        assert!(
            text.contains("ui-kit -> stacker-core (dependency)"),
            "{text}"
        );
        assert!(
            text.contains("ui-kit -> stacker-core (dev-dependency)"),
            "{text}"
        );
        let none = DependencyArrows::declared_in("[dependencies]\nsyn = \"2\"\n", &members);
        assert!(DependencyArrows::compare("code-rules", &none).is_ok());
        let missing = DependencyArrows::compare("stacker-ui", &none).expect_err("arrows are drawn");
        assert!(
            missing.contains("stacker-ui -> ui-kit (dependency) is in the design"),
            "{missing}"
        );
    }

    /// A module the root declares and the map leaves out fails, and the text names it; so do a
    /// missing section, a map line for a module that is not declared and a path without an arrow.
    #[test]
    fn a_module_missing_from_the_map_fails_and_is_named() {
        let whole = "//! # Purpose\n//! Does things.\n//!\n//! # Module map\n//! - `first`: one.\n\
                     //! - `second`: two.\n//!\n//! # Data path\n//! input → `first` → output.\n\
                     pub mod first;\npub mod second;\n";
        assert!(CrateHeader::problems(whole).is_empty());
        let without_second = whole.replace("//! - `second`: two.\n", "");
        let problems = CrateHeader::problems(&without_second);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("`second`"), "{problems:?}");
        let extra = whole.replace("pub mod second;\n", "");
        let problems = CrateHeader::problems(&extra);
        assert!(
            problems.iter().any(|text| text.contains("`second`")),
            "{problems:?}"
        );
        let no_map = "//! # Purpose\n//! Does things.\n//!\n//! # Data path\n//! a → b.\n";
        assert!(
            CrateHeader::problems(no_map)
                .iter()
                .any(|text| text.contains("# Module map")),
        );
        let no_arrow = whole.replace("input → `first` → output.", "input to output.");
        assert!(
            CrateHeader::problems(&no_arrow)
                .iter()
                .any(|text| text.contains("no arrow")),
        );
    }

    /// A header whose sections are not in the order Purpose, Module map, Data path fails.
    #[test]
    fn sections_out_of_order_fail() {
        let in_order = "//! # Purpose\n//! Does things.\n//!\n//! # Module map\n//! - `first`: one.\n\
                        //!\n//! # Data path\n//! input → `first` → output.\npub mod first;\n";
        assert!(CrateHeader::problems(in_order).is_empty());
        let swapped = "//! # Module map\n//! - `first`: one.\n//!\n//! # Purpose\n//! Does things.\n\
                       //!\n//! # Data path\n//! input → `first` → output.\npub mod first;\n";
        let problems = CrateHeader::problems(swapped);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("order"), "{problems:?}");
    }

    /// A stage whose owning type or entry method the crate does not declare fails, and the text
    /// names the stage; so does a type of the input or output column that no crate declares.
    #[test]
    fn a_stage_owner_that_does_not_exist_fails_and_is_named() {
        let source =
            "pub struct Reader;\nimpl Reader {\n    pub fn read() {}\n}\npub struct Page;\n";
        let files = vec![RustFile::from_source("src/lib.rs", source).expect("parses")];
        let indexes = BTreeMap::from([("pages".to_string(), CrateIndex::of(&files))]);
        let table = |row: &str| {
            format!(
                "## The path of the data\n\n| Stage | Crate | Entry | Owner | In | Out |\n\
                 |---|---|---|---|---|---|\n{row}\n"
            )
        };
        let good = table("| Read | `pages` | `Reader::read` | `Reader` | `Path` | `Page` |");
        assert!(ArchitectureDocument::stage_problems(&good, &indexes).is_empty());
        let no_owner = table("| Read | `pages` | `Reader::read` | `Writer` | `Path` | `Page` |");
        let problems = ArchitectureDocument::stage_problems(&no_owner, &indexes);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("`Writer`") && problems[0].contains("`Read`"));
        let no_entry = table("| Read | `pages` | `Reader::write` | `Reader` | `Path` | `Page` |");
        let problems = ArchitectureDocument::stage_problems(&no_entry, &indexes);
        assert!(problems[0].contains("`Reader::write`"), "{problems:?}");
        let no_type = table("| Read | `pages` | `Reader::read` | `Reader` | `Path` | `Sheet` |");
        let problems = ArchitectureDocument::stage_problems(&no_type, &indexes);
        assert!(problems[0].contains("`Sheet`"), "{problems:?}");
        assert_eq!(
            ArchitectureDocument::stage_problems("no table\n", &indexes).len(),
            1
        );
    }

    /// An entry that calls a stage before one the flow lists first fails, and the text names the
    /// entry and the stage; so does a stage that is never called and an entry that is missing.
    #[test]
    fn stages_called_out_of_order_fail_and_are_named() {
        let source = "pub struct Run;\nimpl Run {\n    pub fn go(&self) {\n        self.decode();\n        \
                      self.align(Self::measure());\n        self.fuse();\n    }\n}\n";
        let flow =
            |calls: &[&str]| -> Vec<String> { calls.iter().map(|call| call.to_string()).collect() };
        assert!(
            FlowOrder::problems(
                source,
                "Run::go",
                &flow(&["decode", "measure", "align", "fuse"])
            )
            .is_empty()
        );
        let swapped = FlowOrder::problems(source, "Run::go", &flow(&["fuse", "decode"]));
        assert_eq!(swapped.len(), 1, "{swapped:?}");
        assert!(swapped[0].contains("Run::go") && swapped[0].contains("`decode`"));
        let never = FlowOrder::problems(source, "Run::go", &flow(&["decode", "write"]));
        assert!(never[0].contains("`write` is never called"), "{never:?}");
        let missing = FlowOrder::problems(source, "Run::stop", &flow(&["decode"]));
        assert!(missing[0].contains("no such method"), "{missing:?}");
    }
}

/// The glossary file and the vocabulary that the `names` guard reads.
mod names {
    use super::*;

    /// Every acronym of the design's table is in `docs/glossary.md` with an expansion, and every
    /// short name and library word has its reason.
    #[test]
    fn glossary_lists_every_acronym_with_its_expansion() {
        let path = Workspace::locate().root().join("docs/glossary.md");
        let text = std::fs::read_to_string(&path).expect("docs/glossary.md exists");
        let glossary = Glossary::parse(&text);
        for entry in glossary.entries() {
            assert!(
                !entry.words.is_empty(),
                "a row without a word: {}",
                entry.meaning
            );
            assert!(
                !entry.meaning.is_empty(),
                "`{}` has no expansion or reason",
                entry.words.join(", ")
            );
        }
        let words = glossary.words();
        let required = [
            "raw", "cr3", "tiff", "ifd", "png", "jpeg", "jpg", "svg", "exif", "icc", "trc", "xyz",
            "rgb", "rgba", "bgra", "srgb", "hsla", "bt709", "sift", "ransac", "knn", "ecc", "fft",
            "fgs", "dmap", "pmax", "dof", "rmse", "mse", "psnr", "zncc", "lcg", "ffi", "api",
            "cli", "ui", "gpui", "cpu", "gpu", "os", "io", "utf", "xdg", "rss", "kb", "x", "y",
            "id", "cx", "libraw", "libvips", "vips", "opencv", "rayon",
        ];
        for word in required {
            assert!(
                words.iter().any(|known| known == word),
                "`{word}` is not in the glossary"
            );
        }
    }

    /// The vocabulary file is sorted, lowercase, one word per line, so a review sees each new
    /// word in the diff.
    #[test]
    fn vocabulary_is_sorted_lowercase_words() {
        let path = Names::vocabulary_path(&Workspace::locate());
        let text = std::fs::read_to_string(&path).expect("the vocabulary file exists");
        let words: Vec<&str> = text.lines().filter(|line| !line.starts_with('#')).collect();
        let mut sorted = words.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(
            words, sorted,
            "keep the vocabulary sorted, one word per line, no duplicates"
        );
        for word in words {
            assert!(
                !word.is_empty() && word.chars().all(|character| character.is_ascii_lowercase()),
                "`{word}` is not a lowercase word"
            );
        }
    }
}

/// The pins of the tests: inventory, assertions, constants and disabled tests.
mod tests {
    use super::*;

    /// The crates whose tests are pinned.
    const PINNED: [&str; 4] = ["stacker-core", "ui-kit", "stacker-ui", "code-rules"];

    /// The pin files of the pinned crates.
    struct PinFiles;

    impl PinFiles {
        /// Checks `current` of every pinned crate against its pin file and fails with every loss.
        fn check(file_name: &str, current: fn(&TestPins) -> Vec<String>) {
            let workspace = Workspace::locate();
            let mut failures = Vec::new();
            for name in PINNED {
                let pins = TestPins::of(&workspace, name).expect("the sources of the crate parse");
                if let Err(text) = pins.check(file_name, &current(&pins)) {
                    failures.push(format!("{name}: {text}"));
                }
            }
            assert!(failures.is_empty(), "{}", failures.join("\n"));
        }
    }

    /// Every baseline test name is still a test function, unless `retired.txt` retires it.
    #[test]
    fn no_baseline_test_is_lost() {
        PinFiles::check(TestPins::NAMES_FILE, TestPins::test_names);
    }

    /// Every baseline assertion signature is still in the test code: no assertion is deleted and
    /// no tolerance or comparison changes.
    #[test]
    fn no_assertion_is_weakened() {
        PinFiles::check(TestPins::ASSERTIONS_FILE, TestPins::assertions);
    }

    /// Every numeric constant of the baseline test code is still declared with the same value.
    #[test]
    fn no_test_constant_changes() {
        PinFiles::check(TestPins::CONSTANTS_FILE, TestPins::constants);
    }

    /// The integration targets of each pinned crate are the ones `targets.txt` lists.
    #[test]
    fn targets_match_the_design() {
        let workspace = Workspace::locate();
        let mut failures = Vec::new();
        for name in PINNED {
            if let Err(text) = TestTargets::check(&workspace.crate_named(name)) {
                failures.push(text);
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// Every target that reads real photos requires `real-data`, a target that requires it reads
    /// them, only `real_*` targets name the real-photo fixtures, and no manifest keeps a target
    /// from running (`required-features` elsewhere, `test = false`, `harness = false`,
    /// `autotests = false`).
    #[test]
    fn real_data_targets_require_the_feature() {
        let workspace = Workspace::locate();
        let mut failures = Vec::new();
        for tree in workspace.crates() {
            if let Err(text) = TestTargets::check_real_data(&tree) {
                failures.push(text);
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// No test function, test module or test file carries a `cfg` outside the allow-list, so no
    /// test is compiled out where the gate runs.
    #[test]
    fn no_test_is_compiled_out() {
        let workspace = Workspace::locate();
        for name in PINNED {
            let gated = TestPins::of(&workspace, name)
                .expect("the sources of the crate parse")
                .gated();
            assert!(gated.is_empty(), "{name}:\n  {}", gated.join("\n  "));
        }
    }

    /// Every allowed `cfg` sits in its scope: `real-data` in `tests/real_*`, `fixtures` in the
    /// tests of `stacker-ui`, `testkit` on the `testkit` module.
    #[test]
    fn no_test_gate_is_out_of_place() {
        let workspace = Workspace::locate();
        for name in PINNED {
            let pins = TestPins::of(&workspace, name).expect("the sources of the crate parse");
            let misplaced = pins.misplaced_gates();
            assert!(
                misplaced.is_empty(),
                "{name}:\n  {}",
                misplaced.join("\n  ")
            );
        }
    }

    /// No test is switched off: no `#[ignore]`, no `#[cfg(any())]`, no `todo!` or
    /// `unimplemented!` in test code.
    #[test]
    fn no_disabled_test() {
        let workspace = Workspace::locate();
        for name in PINNED {
            let disabled = TestPins::of(&workspace, name)
                .expect("the sources of the crate parse")
                .disabled();
            assert!(disabled.is_empty(), "{name}:\n  {}", disabled.join("\n  "));
        }
    }
}

/// The arrows between the workspace's crates.
mod architecture {
    use super::*;

    /// Each manifest's internal `[dependencies]` and `[dev-dependencies]` equal the arrow table
    /// of the design.
    #[test]
    fn dependency_arrows_match_the_design() {
        let checked = DependencyArrows::check(&Workspace::locate());
        assert!(
            checked.is_ok(),
            "{}",
            checked.clone().err().unwrap_or_default()
        );
    }

    /// Each entry point of `ARCHITECTURE.md` calls its stages in the order the file lists them.
    #[test]
    fn entry_points_call_stages_in_flow_order() {
        let checked = FlowOrder::check(&Workspace::locate());
        assert!(
            checked.is_ok(),
            "{}",
            checked.clone().err().unwrap_or_default()
        );
    }

    /// Every owning type and entry method that `ARCHITECTURE.md` names in its stage table exists
    /// in the crate of its row.
    #[test]
    fn every_stage_owner_exists() {
        let checked = ArchitectureDocument::check_stage_owners(&Workspace::locate());
        assert!(
            checked.is_ok(),
            "{}",
            checked.clone().err().unwrap_or_default()
        );
    }

    /// Each crate root opens with a purpose, a module map that names every module it declares
    /// and a data path.
    #[test]
    fn every_crate_header_has_purpose_module_map_and_data_path() {
        let checked = CrateHeader::check(&Workspace::locate());
        assert!(
            checked.is_ok(),
            "{}",
            checked.clone().err().unwrap_or_default()
        );
    }
}

/// The allowance files once the refactor is finished: every line left is a permanent exception
/// with a reason, and none is debt.
mod closed {
    use super::*;

    /// Reads the allowance lines of one rule over every crate of the workspace.
    struct ClosedLines;

    impl ClosedLines {
        /// Every line of `rule`, over every crate, that `keep` accepts, as `<crate>: <line>`.
        fn matching(rule: &str, keep: impl Fn(&Line) -> bool) -> Vec<String> {
            let mut found = Vec::new();
            for tree in Workspace::locate().crates() {
                let allowance = Allowance::read(tree.root(), rule)
                    .unwrap_or_else(|failure| panic!("{}: {rule}: {failure}", tree.name()));
                for line in allowance.lines().iter().filter(|line| keep(line)) {
                    found.push(format!("{}: {}", tree.name(), line.key()));
                }
            }
            found
        }

        /// The lines of `rule` that `keep` accepts and that have no reason or an open-debt one.
        fn unreasoned(rule: &str, keep: impl Fn(&Line) -> bool) -> Vec<String> {
            Self::matching(rule, |line| keep(line) && line.is_open_debt())
        }

        /// Fails when `rule` has any line at all that `keep` accepts: a rule that claims zero.
        fn assert_none(rule: &str, keep: impl Fn(&Line) -> bool) {
            let lines = Self::matching(rule, keep);
            assert!(
                lines.is_empty(),
                "{rule} is closed at zero lines, so a reasoned line fails too:\n{}",
                lines.join("\n")
            );
        }

        /// A line about a file that is neither a test nor an example.
        fn in_production(line: &Line) -> bool {
            !Self::in_tests_and_examples(line)
        }

        /// A line about a file under `tests/` or `examples/`, or about a `tests` module.
        fn in_tests_and_examples(line: &Line) -> bool {
            line.file.starts_with("tests/")
                || line.file.starts_with("examples/")
                || line.item.starts_with("tests::")
        }

        /// Every line.
        fn anywhere(_line: &Line) -> bool {
            true
        }
    }

    /// Every line of every allowance file, of every rule and crate, carries a reason that does
    /// not start with `debt`.
    #[test]
    fn every_allowance_line_has_a_reason() {
        let mut open = Vec::new();
        for rule in RuleCatalog::all() {
            for line in ClosedLines::unreasoned(rule.name(), ClosedLines::anywhere) {
                open.push(format!("{}: {line}", rule.name()));
            }
        }
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// Every crate root (`lib.rs`, `main.rs` and each binary) declares `#![deny(missing_docs)]`.
    #[test]
    fn every_crate_denies_missing_docs() {
        let mut missing = Vec::new();
        for tree in Workspace::locate().crates() {
            for path in tree.file_paths() {
                let is_root = path == "src/lib.rs"
                    || path == "src/main.rs"
                    || (path.starts_with("src/bin/") && path.matches('/').count() == 2);
                let source = std::fs::read_to_string(tree.root().join(&path)).unwrap_or_default();
                if is_root
                    && !source
                        .lines()
                        .any(|line| line.trim() == "#![deny(missing_docs)]")
                {
                    missing.push(format!("{}: {path}", tree.name()));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "crate roots without #![deny(missing_docs)]:\n{}",
            missing.join("\n")
        );
    }

    /// No free function of production code stays listed without a reason.
    #[test]
    fn free_functions_in_production() {
        let open = ClosedLines::unreasoned("free_functions", ClosedLines::in_production);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// No free function of a test or an example stays listed without a reason.
    #[test]
    fn free_functions_in_tests_and_examples() {
        let open = ClosedLines::unreasoned("free_functions", ClosedLines::in_tests_and_examples);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// No function of production code over its length limit stays listed without a reason.
    #[test]
    fn method_length() {
        let open = ClosedLines::unreasoned("method_length", ClosedLines::in_production);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("method_length", ClosedLines::in_production);
    }

    /// No test or example function over its length limit stays listed without a reason.
    #[test]
    fn test_function_length() {
        let open = ClosedLines::unreasoned("method_length", ClosedLines::in_tests_and_examples);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("method_length", ClosedLines::in_tests_and_examples);
    }

    /// No `lint_suppressions` line stays listed without a reason, and none names a file-scope attribute or `too_many_arguments`, whatever its reason.
    #[test]
    fn lint_suppressions() {
        let open = ClosedLines::unreasoned("lint_suppressions", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        let forbidden = ClosedLines::matching("lint_suppressions", |line| {
            line.item.starts_with("(file)") || line.item.contains("too_many_arguments")
        });
        assert!(
            forbidden.is_empty(),
            "a file-scope attribute or too_many_arguments is never an exception:\n{}",
            forbidden.join("\n")
        );
    }

    /// No `macro_definitions` line stays listed without a reason.
    #[test]
    fn macro_definitions() {
        let open = ClosedLines::unreasoned("macro_definitions", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("macro_definitions", ClosedLines::anywhere);
    }

    /// No `impl_location` line stays listed without a reason.
    #[test]
    fn impl_location() {
        let open = ClosedLines::unreasoned("impl_location", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("impl_location", ClosedLines::anywhere);
    }

    /// No `single_implementer_traits` line stays listed without a reason.
    #[test]
    fn single_implementer_traits() {
        let open = ClosedLines::unreasoned("single_implementer_traits", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// No `panics_in_production` line stays listed without a reason.
    #[test]
    fn panics_in_production() {
        let open = ClosedLines::unreasoned("panics_in_production", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// No `unsafe_sites` line stays listed without a reason.
    #[test]
    fn unsafe_sites() {
        let open = ClosedLines::unreasoned("unsafe_sites", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// No `names` line stays listed without a reason.
    #[test]
    fn names() {
        let open = ClosedLines::unreasoned("names", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
    }

    /// No `forbidden_module_names` line stays listed without a reason.
    #[test]
    fn forbidden_module_names() {
        let open = ClosedLines::unreasoned("forbidden_module_names", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("forbidden_module_names", ClosedLines::anywhere);
    }

    /// No `missing_docs` line stays listed without a reason.
    #[test]
    fn missing_docs() {
        let open = ClosedLines::unreasoned("missing_docs", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("missing_docs", ClosedLines::anywhere);
    }

    /// No `file_headers` line stays listed without a reason.
    #[test]
    fn file_headers() {
        let open = ClosedLines::unreasoned("file_headers", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("file_headers", ClosedLines::anywhere);
    }

    /// No `doc_code_blocks` line stays listed without a reason.
    #[test]
    fn doc_code_blocks() {
        let open = ClosedLines::unreasoned("doc_code_blocks", ClosedLines::anywhere);
        assert!(
            open.is_empty(),
            "lines without a reason:\n{}",
            open.join("\n")
        );
        ClosedLines::assert_none("doc_code_blocks", ClosedLines::anywhere);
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

    /// Every `unwrap`, `expect` and `panic!` outside test code in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("stacker-core", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("stacker-core", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `stacker-core` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("stacker-core", &ImplLocation);
    }

    /// Every trait of `stacker-core` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("stacker-core", &SingleImplementerTraits);
    }

    /// Every declared identifier of `stacker-core` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("stacker-core", &Names::load(&Workspace::locate()));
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

    /// Every `unwrap`, `expect` and `panic!` outside test code in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("ui-kit", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("ui-kit", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `ui-kit` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("ui-kit", &ImplLocation);
    }

    /// Every trait of `ui-kit` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("ui-kit", &SingleImplementerTraits);
    }

    /// Every declared identifier of `ui-kit` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("ui-kit", &Names::load(&Workspace::locate()));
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

    /// Every `unwrap`, `expect` and `panic!` outside test code in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("stacker-ui", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("stacker-ui", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `stacker-ui` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("stacker-ui", &ImplLocation);
    }

    /// Every trait of `stacker-ui` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("stacker-ui", &SingleImplementerTraits);
    }

    /// Every declared identifier of `stacker-ui` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("stacker-ui", &Names::load(&Workspace::locate()));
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

    /// Every `unwrap`, `expect` and `panic!` outside test code in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("code-rules", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("code-rules", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `code-rules` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("code-rules", &ImplLocation);
    }

    /// Every trait of `code-rules` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("code-rules", &SingleImplementerTraits);
    }

    /// Every declared identifier of `code-rules` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("code-rules", &Names::load(&Workspace::locate()));
    }
}

/// The guards of `stacker-core-fixtures`.
mod stacker_core_fixtures {
    use super::*;

    /// Every free function of `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn free_functions() {
        Guard::run("stacker-core-fixtures", &FreeFunctions);
    }

    /// Every function of `stacker-core-fixtures` over its length limit is listed in its allowance file, and no listed line is stale.
    #[test]
    fn method_length() {
        Guard::run("stacker-core-fixtures", &MethodLength);
    }

    /// Every item without a doc comment in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("stacker-core-fixtures", &MissingDocs);
    }

    /// Every file without a `//!` header in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("stacker-core-fixtures", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("stacker-core-fixtures", &DocCodeBlocks);
    }

    /// Every lint suppression in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("stacker-core-fixtures", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("stacker-core-fixtures", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("stacker-core-fixtures", &ForbiddenModuleNames);
    }

    /// Every `unwrap`, `expect` and `panic!` outside test code in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("stacker-core-fixtures", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("stacker-core-fixtures", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `stacker-core-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("stacker-core-fixtures", &ImplLocation);
    }

    /// Every trait of `stacker-core-fixtures` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("stacker-core-fixtures", &SingleImplementerTraits);
    }

    /// Every declared identifier of `stacker-core-fixtures` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("stacker-core-fixtures", &Names::load(&Workspace::locate()));
    }
}

/// The guards of `ui-kit-fixtures`.
mod ui_kit_fixtures {
    use super::*;

    /// Every free function of `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn free_functions() {
        Guard::run("ui-kit-fixtures", &FreeFunctions);
    }

    /// Every function of `ui-kit-fixtures` over its length limit is listed in its allowance file, and no listed line is stale.
    #[test]
    fn method_length() {
        Guard::run("ui-kit-fixtures", &MethodLength);
    }

    /// Every item without a doc comment in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("ui-kit-fixtures", &MissingDocs);
    }

    /// Every file without a `//!` header in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("ui-kit-fixtures", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("ui-kit-fixtures", &DocCodeBlocks);
    }

    /// Every lint suppression in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("ui-kit-fixtures", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("ui-kit-fixtures", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("ui-kit-fixtures", &ForbiddenModuleNames);
    }

    /// Every `unwrap`, `expect` and `panic!` outside test code in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("ui-kit-fixtures", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("ui-kit-fixtures", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `ui-kit-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("ui-kit-fixtures", &ImplLocation);
    }

    /// Every trait of `ui-kit-fixtures` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("ui-kit-fixtures", &SingleImplementerTraits);
    }

    /// Every declared identifier of `ui-kit-fixtures` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("ui-kit-fixtures", &Names::load(&Workspace::locate()));
    }
}

/// The guards of `stacker-ui-fixtures`.
mod stacker_ui_fixtures {
    use super::*;

    /// Every free function of `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn free_functions() {
        Guard::run("stacker-ui-fixtures", &FreeFunctions);
    }

    /// Every function of `stacker-ui-fixtures` over its length limit is listed in its allowance file, and no listed line is stale.
    #[test]
    fn method_length() {
        Guard::run("stacker-ui-fixtures", &MethodLength);
    }

    /// Every item without a doc comment in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn missing_docs() {
        Guard::run("stacker-ui-fixtures", &MissingDocs);
    }

    /// Every file without a `//!` header in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn file_headers() {
        Guard::run("stacker-ui-fixtures", &FileHeaders);
    }

    /// Every doc code block that is not `text` in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn doc_code_blocks() {
        Guard::run("stacker-ui-fixtures", &DocCodeBlocks);
    }

    /// Every lint suppression in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn lint_suppressions() {
        Guard::run("stacker-ui-fixtures", &LintSuppressions);
    }

    /// Every `macro_rules!` definition in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn macro_definitions() {
        Guard::run("stacker-ui-fixtures", &MacroDefinitions);
    }

    /// Every file or module with a forbidden name in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn forbidden_module_names() {
        Guard::run("stacker-ui-fixtures", &ForbiddenModuleNames);
    }

    /// Every `unwrap`, `expect` and `panic!` outside test code in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn panics_in_production() {
        Guard::run("stacker-ui-fixtures", &PanicsInProduction);
    }

    /// Every `unsafe` site outside the named files in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn unsafe_sites() {
        Guard::run("stacker-ui-fixtures", &UnsafeSites);
    }

    /// Every inherent `impl` away from its type in `stacker-ui-fixtures` is listed in its allowance file, and no listed line is stale.
    #[test]
    fn impl_location() {
        Guard::run("stacker-ui-fixtures", &ImplLocation);
    }

    /// Every trait of `stacker-ui-fixtures` with fewer than two implementers is listed in its allowance file, and no listed line is stale.
    #[test]
    fn single_implementer_traits() {
        Guard::run("stacker-ui-fixtures", &SingleImplementerTraits);
    }

    /// Every declared identifier of `stacker-ui-fixtures` with a word outside the vocabulary is listed in its allowance file, and no listed line is stale.
    #[test]
    fn names() {
        Guard::run("stacker-ui-fixtures", &Names::load(&Workspace::locate()));
    }
}
