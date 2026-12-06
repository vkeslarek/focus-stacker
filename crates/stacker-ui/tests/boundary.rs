//! T47: the UI reaches the core only through `stacker_core::api` (API AC 7,
//! design.md boundary rule 1). Tests may also use `stacker_core::testkit`.

use std::path::{Path, PathBuf};

/// The prefix of the paths of the fixtures crate, which is test code and so may use `testkit`.
const FIXTURES_CRATE: &str = "stacker-ui-fixtures/";

/// The text that starts a path into `stacker_core`.
const NEEDLE: &str = concat!("stacker", "_core::");

/// Scans Rust sources for the `stacker_core` modules they name.
struct BoundaryScan;

impl BoundaryScan {
    /// The modules of `stacker_core` a source file names, one entry per path
    /// (`use stacker_core::{a, b::c}` names `a` and `b`).
    fn core_modules(source: &str) -> Vec<String> {
        let mut found = Vec::new();
        for line in source.lines() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            let mut rest = line;
            while let Some(position) = rest.find(NEEDLE) {
                rest = &rest[position + NEEDLE.len()..];
                if let Some(group) = rest.strip_prefix('{') {
                    // The group may span lines; read its top-level entries.
                    let entries = Self::group_entries(source, line, group);
                    found.extend(
                        entries
                            .iter()
                            .map(|entry| Self::module_name(entry))
                            .filter(|module| !module.is_empty()),
                    );
                } else {
                    found.push(Self::module_name(rest));
                }
            }
        }
        found
    }

    /// The leading identifier of `text`, after its leading white space.
    fn module_name(text: &str) -> String {
        text.trim()
            .chars()
            .take_while(|character| character.is_alphanumeric() || *character == '_')
            .collect::<String>()
    }

    /// The top-level entries of the braced group that starts `group`, read from `source` past
    /// `line` when the group spans lines.
    fn group_entries(source: &str, line: &str, group: &str) -> Vec<String> {
        let mut depth = 0;
        let mut entry = String::new();
        let mut entries = Vec::new();
        let after_line = source
            .split_once(line)
            .map_or(group, |(_, after)| after)
            .to_string();
        let text = format!("{group}{after_line}");
        for character in text.chars() {
            match character {
                '{' => {
                    depth += 1;
                    entry.push(character);
                }
                '}' if depth == 0 => {
                    entries.push(std::mem::take(&mut entry));
                    break;
                }
                '}' => {
                    depth -= 1;
                    entry.push(character);
                }
                ',' if depth == 0 => entries.push(std::mem::take(&mut entry)),
                _ => entry.push(character),
            }
        }
        entries
    }

    /// The modules in `source` that the file at `relative_path` may not name.
    fn violations(relative_path: &str, source: &str) -> Vec<String> {
        let in_tests =
            relative_path.starts_with("tests/") || relative_path.starts_with(FIXTURES_CRATE);
        Self::core_modules(source)
            .into_iter()
            .filter(|module| module != "api" && !(in_tests && module == "testkit"))
            .collect()
    }

    /// Adds every `.rs` file below `folder` to `found`.
    fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                Self::rust_files(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
}

/// Neither the application, its tests nor the fixtures crate name a `stacker_core` module other than `api` (and `testkit` in test code).
#[test]
fn ui_uses_only_stacker_core_api() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = root.join("../stacker-ui-fixtures");
    let mut files = Vec::new();
    BoundaryScan::rust_files(&root.join("src"), &mut files);
    BoundaryScan::rust_files(&root.join("tests"), &mut files);
    BoundaryScan::rust_files(&fixtures.join("src"), &mut files);

    let mut offenders = Vec::new();
    for path in &files {
        let relative_path = match path.strip_prefix(&fixtures) {
            Ok(inside) => format!("{FIXTURES_CRATE}{}", inside.to_string_lossy()),
            Err(_) => path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        }
        .replace('\\', "/");
        if relative_path == "tests/boundary.rs" {
            continue;
        }
        let bad = BoundaryScan::violations(&relative_path, &std::fs::read_to_string(path).unwrap());
        if !bad.is_empty() {
            offenders.push(format!("{relative_path}: {}", bad.join(", ")));
        }
    }
    assert!(
        offenders.is_empty(),
        "these files use stacker_core outside `api`:\n{}",
        offenders.join("\n")
    );
}

/// The old views tree and the bridge are gone from the sources and the tests.
#[test]
fn no_old_views_tree_or_bridge() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for gone in [
        "src/views",
        "src/bridge.rs",
        "tests/bridge.rs",
        "tests/common",
    ] {
        assert!(!root.join(gone).exists(), "{gone} is gone since Phase 12");
    }
    let library = std::fs::read_to_string(root.join("src/lib.rs")).unwrap();
    for module in ["views", "bridge"] {
        assert!(
            !library.contains(&format!("mod {module};")),
            "lib.rs declares no `{module}` module"
        );
    }
    let mut files = Vec::new();
    BoundaryScan::rust_files(&root.join("src"), &mut files);
    BoundaryScan::rust_files(&root.join("tests"), &mut files);
    for path in files {
        if path.ends_with("tests/boundary.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        assert!(
            !source.contains("CoreBridge"),
            "{} still names CoreBridge",
            path.display()
        );
    }
}

/// The boundary scan reports other modules, reads grouped paths and ignores comments.
#[test]
fn boundary_scan_catches_other_modules() {
    let bad = format!("use {NEEDLE}library::ItemId;\nlet x = {NEEDLE}image::Rgba8::default();");
    assert_eq!(
        BoundaryScan::violations("src/x.rs", &bad),
        ["library", "image"]
    );
    let group = format!("use {NEEDLE}{{api::Stacker, session::Session}};");
    assert_eq!(BoundaryScan::violations("src/x.rs", &group), ["session"]);
    let grouped_paths_over_lines =
        format!("use {NEEDLE}{{\n    api::Stacker,\n    wizard::Wizard,\n}};");
    assert_eq!(
        BoundaryScan::violations("src/x.rs", &grouped_paths_over_lines),
        ["wizard"]
    );
    let ok = format!("use {NEEDLE}api::Command;\n// {NEEDLE}library is only a comment");
    assert!(BoundaryScan::violations("src/x.rs", &ok).is_empty());
    let testkit = format!("use {NEEDLE}testkit::files;");
    assert!(BoundaryScan::violations("src/x.rs", &testkit) == ["testkit"]);
    assert!(BoundaryScan::violations("tests/x.rs", &testkit).is_empty());
    assert!(BoundaryScan::violations("stacker-ui-fixtures/src/x.rs", &testkit).is_empty());
    assert_eq!(
        BoundaryScan::violations("stacker-ui-fixtures/src/x.rs", &bad),
        ["library", "image"]
    );
}
