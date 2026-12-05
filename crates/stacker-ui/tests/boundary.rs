//! T47: the UI reaches the core only through `stacker_core::api` (API AC 7,
//! design.md boundary rule 1). Tests may also use `stacker_core::testkit`.
//!
//! The modules written before the facade still import core types; they are
//! on `LEGACY` until Phase 12 removes them, and the list only shrinks.

use std::path::{Path, PathBuf};

/// Files that predate the facade (`bridge.rs`, `views/`, their tests).
const LEGACY: &[&str] = &[
    "src/bridge.rs",
    "src/thumbnails.rs",
    "src/views/browser.rs",
    "src/views/groups.rs",
    "src/views/navigation.rs",
    "src/views/toolbar.rs",
    "src/views/wizard/frames.rs",
    "src/views/wizard/method.rs",
    "src/views/wizard/mod.rs",
    "src/views/wizard/processing.rs",
    "tests/app.rs",
    "tests/bridge.rs",
    "tests/browser.rs",
    "tests/common/mod.rs",
    "tests/groups.rs",
    "tests/thumbnails.rs",
    "tests/toolbar.rs",
    "tests/ui.rs",
    "tests/wizard_method.rs",
    "tests/wizard_processing.rs",
    "tests/wizard_shell.rs",
];

const NEEDLE: &str = concat!("stacker", "_core::");

/// The modules of `stacker_core` a source file names, one entry per path
/// (`use stacker_core::{a, b::c}` names `a` and `b`).
fn core_modules(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find(NEEDLE) {
            rest = &rest[at + NEEDLE.len()..];
            let ident = |s: &str| {
                s.trim()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<String>()
            };
            if let Some(group) = rest.strip_prefix('{') {
                // The group may span lines; read its top-level entries.
                let mut depth = 0;
                let mut entry = String::new();
                let mut entries = Vec::new();
                let all = source
                    .split_once(line)
                    .map_or(group, |(_, after)| after)
                    .to_string();
                let text = format!("{group}{all}");
                for c in text.chars() {
                    match c {
                        '{' => {
                            depth += 1;
                            entry.push(c);
                        }
                        '}' if depth == 0 => {
                            entries.push(std::mem::take(&mut entry));
                            break;
                        }
                        '}' => {
                            depth -= 1;
                            entry.push(c);
                        }
                        ',' if depth == 0 => entries.push(std::mem::take(&mut entry)),
                        _ => entry.push(c),
                    }
                }
                found.extend(entries.iter().map(|e| ident(e)).filter(|m| !m.is_empty()));
            } else {
                found.push(ident(rest));
            }
        }
    }
    found
}

/// The modules in `source` that `rel` may not name.
fn violations(rel: &str, source: &str) -> Vec<String> {
    let in_tests = rel.starts_with("tests/");
    core_modules(source)
        .into_iter()
        .filter(|m| m != "api" && !(in_tests && m == "testkit"))
        .collect()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn ui_uses_only_stacker_core_api() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("tests"), &mut files);

    let mut offenders = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel == "tests/boundary.rs" || LEGACY.contains(&rel.as_str()) {
            continue;
        }
        let bad = violations(&rel, &std::fs::read_to_string(path).unwrap());
        if !bad.is_empty() {
            offenders.push(format!("{rel}: {}", bad.join(", ")));
        }
    }
    assert!(
        offenders.is_empty(),
        "these files use stacker_core outside `api`:\n{}",
        offenders.join("\n")
    );

    // The allow-list names only files that still exist and still need it.
    for rel in LEGACY {
        let path = root.join(rel);
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{rel} left the legacy list but is gone: remove it"));
        assert!(
            !violations(rel, &source).is_empty(),
            "{rel} is clean now: remove it from LEGACY"
        );
    }
}

#[test]
fn boundary_scan_catches_other_modules() {
    let bad = format!("use {NEEDLE}library::ItemId;\nlet x = {NEEDLE}image::Rgba8::default();");
    assert_eq!(violations("src/x.rs", &bad), ["library", "image"]);
    let group = format!("use {NEEDLE}{{api::Stacker, session::Session}};");
    assert_eq!(violations("src/x.rs", &group), ["session"]);
    let multi = format!("use {NEEDLE}{{\n    api::Stacker,\n    wizard::Wizard,\n}};");
    assert_eq!(violations("src/x.rs", &multi), ["wizard"]);
    let ok = format!("use {NEEDLE}api::Command;\n// {NEEDLE}library is only a comment");
    assert!(violations("src/x.rs", &ok).is_empty());
    let testkit = format!("use {NEEDLE}testkit::files;");
    assert!(violations("src/x.rs", &testkit) == ["testkit"]);
    assert!(violations("tests/x.rs", &testkit).is_empty());
}
