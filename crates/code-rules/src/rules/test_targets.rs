//! The integration test targets of a crate, pinned in `code-rules/targets.txt`.

use std::collections::BTreeSet;

use crate::guard::WRITE_ALLOWANCE;
use crate::workspace::SourceTree;

/// The integration test targets of one crate: each `tests/<name>.rs`, each `tests/<name>/main.rs`
/// and each `[[test]]` of the manifest.
pub struct TestTargets;

impl TestTargets {
    /// The file that lists the targets a crate may have.
    pub const FILE: &'static str = "targets.txt";

    /// The names of the targets of the crate at `tree`, sorted.
    pub fn of(tree: &SourceTree) -> Vec<String> {
        let mut targets: BTreeSet<String> = BTreeSet::new();
        if let Ok(entries) = std::fs::read_dir(tree.root().join("tests")) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() && path.join("main.rs").is_file() {
                    targets.insert(name);
                } else if let Some(stem) = name.strip_suffix(".rs") {
                    targets.insert(stem.to_string());
                }
            }
        }
        let manifest = std::fs::read_to_string(tree.root().join("Cargo.toml")).unwrap_or_default();
        targets.extend(Self::declared_in(&manifest));
        targets.into_iter().collect()
    }

    /// The names of the `[[test]]` tables of a manifest.
    pub fn declared_in(manifest: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut in_test_table = false;
        for line in manifest.lines().map(str::trim) {
            if line.starts_with('[') {
                in_test_table = line == "[[test]]";
            } else if in_test_table
                && let Some(value) = line.strip_prefix("name")
                && let Some((_, quoted)) = value.split_once('=')
            {
                names.push(quoted.trim().trim_matches('"').to_string());
            }
        }
        names
    }

    /// Compares the listed targets with the found ones. The error names each target that is not
    /// listed and each listed name that does not exist.
    pub fn compare(listed: &[String], found: &[String]) -> Result<(), String> {
        let unlisted: Vec<&String> = found.iter().filter(|name| !listed.contains(name)).collect();
        let stale: Vec<&String> = listed.iter().filter(|name| !found.contains(name)).collect();
        if unlisted.is_empty() && stale.is_empty() {
            return Ok(());
        }
        let mut text = String::new();
        for name in unlisted {
            text.push_str(&format!(
                "  target `{name}` is not in {}; a new target needs a design change first\n",
                Self::FILE
            ));
        }
        for name in stale {
            text.push_str(&format!(
                "  {} lists `{name}` but no such target exists; delete the line\n",
                Self::FILE
            ));
        }
        Err(text)
    }

    /// Checks the targets of the crate at `tree` against its `targets.txt`. A missing file is
    /// written when `CODE_RULES_WRITE_ALLOWANCE` is set, and the check still fails.
    pub fn check(tree: &SourceTree) -> Result<(), String> {
        let path = tree.root().join("code-rules").join(Self::FILE);
        let found = Self::of(tree);
        let Ok(text) = std::fs::read_to_string(&path) else {
            if std::env::var_os(WRITE_ALLOWANCE).is_none() {
                return Err(format!("{} is missing", path.display()));
            }
            let body = format!("# {}\n{}\n", Self::FILE, found.join("\n"));
            let written = std::fs::write(&path, body).is_ok();
            return Err(format!(
                "{} {}; review it and rerun without {WRITE_ALLOWANCE}",
                if written { "wrote" } else { "cannot write" },
                path.display()
            ));
        };
        let listed: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_string)
            .collect();
        Self::compare(&listed, &found)
            .map_err(|text| format!("{} of {}:\n{text}", Self::FILE, tree.name()))
    }
}
