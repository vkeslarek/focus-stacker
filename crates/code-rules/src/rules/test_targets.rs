//! The integration test targets of a crate, pinned in `code-rules/targets.txt`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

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

    /// The feature a target that reads real photos must require.
    pub const REAL_DATA_FEATURE: &'static str = "real-data";

    /// The `required-features` line of each `[[test]]` table of a manifest, by target name. A
    /// target without a table, or without the key, has an empty value.
    pub fn required_features_in(manifest: &str) -> BTreeMap<String, String> {
        let mut features = BTreeMap::new();
        let mut current: Option<String> = None;
        let mut in_test_table = false;
        for line in manifest.lines().map(str::trim) {
            if line.starts_with('[') {
                in_test_table = line == "[[test]]";
                current = None;
            } else if in_test_table && let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "name" => {
                        let name = value.trim().trim_matches('"').to_string();
                        features.entry(name.clone()).or_insert_with(String::new);
                        current = Some(name);
                    }
                    "required-features" => {
                        if let Some(name) = &current {
                            features.insert(name.clone(), value.trim().to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
        features
    }

    /// The targets of `sources` (name and the text of all its files) that read `image_tests` and
    /// do not require the `real-data` feature in `manifest`. One line per target.
    pub fn real_data_without_feature(manifest: &str, sources: &[(String, String)]) -> Vec<String> {
        let features = Self::required_features_in(manifest);
        let quoted = format!("\"{}\"", Self::REAL_DATA_FEATURE);
        sources
            .iter()
            .filter(|(_, text)| text.contains("image_tests"))
            .filter(|(name, _)| {
                !features
                    .get(name)
                    .is_some_and(|value| value.contains(&quoted))
            })
            .map(|(name, _)| {
                format!(
                    "target `{name}` reads image_tests and needs required-features = [{quoted}]"
                )
            })
            .collect()
    }

    /// The name and whole text of each integration target of the crate at `tree`: a
    /// `tests/<name>.rs` file or every `.rs` file below `tests/<name>/`.
    pub fn sources_of(tree: &SourceTree) -> Vec<(String, String)> {
        let mut sources = Vec::new();
        let Ok(entries) = std::fs::read_dir(tree.root().join("tests")) else {
            return sources;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let mut text = String::new();
            if path.is_dir() {
                Self::append_folder(&path, &mut text);
                sources.push((name, text));
            } else if let Some(stem) = name.strip_suffix(".rs") {
                text = Self::code_of(&std::fs::read_to_string(&path).unwrap_or_default());
                sources.push((stem.to_string(), text));
            }
        }
        sources
    }

    /// `source` without its comment lines: a comment that names the folder does not read it.
    fn code_of(source: &str) -> String {
        let lines: Vec<&str> = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        lines.join("\n")
    }

    /// Appends the text of every `.rs` file below `folder` to `text`.
    fn append_folder(folder: &Path, text: &mut String) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                Self::append_folder(&path, text);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                text.push_str(&Self::code_of(
                    &std::fs::read_to_string(&path).unwrap_or_default(),
                ));
            }
        }
    }

    /// Checks that every target of the crate at `tree` that reads `image_tests` requires the
    /// `real-data` feature.
    pub fn check_real_data(tree: &SourceTree) -> Result<(), String> {
        let manifest = std::fs::read_to_string(tree.root().join("Cargo.toml")).unwrap_or_default();
        let missing = Self::real_data_without_feature(&manifest, &Self::sources_of(tree));
        if missing.is_empty() {
            Ok(())
        } else {
            Err(format!("{}:\n  {}", tree.name(), missing.join("\n  ")))
        }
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
