//! The test pins: the inventory of test names, the assertion signatures and the test constants
//! of each crate, written at the baseline and checked against the source.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::file::RustFile;
use crate::guard::WRITE_ALLOWANCE;
use crate::workspace::Workspace;

/// The test code of one crate, with its pin files under `crates/<crate>/code-rules/`.
///
/// The test code of a crate is its own test files and `#[cfg(test)]` modules, its `src/testkit/`
/// files, and every file of its fixtures crate (`<crate>-fixtures`), so a helper that moves into
/// the fixtures crate keeps its assertions pinned.
pub struct TestPins {
    root: PathBuf,
    crate_name: String,
    files: Vec<RustFile>,
}

impl TestPins {
    /// The file of baseline test names: one function name per line.
    pub const NAMES_FILE: &'static str = "tests.txt";
    /// The file of baseline assertion signatures.
    pub const ASSERTIONS_FILE: &'static str = "assertions.txt";
    /// The file of baseline test constants, as `<type> <value>`.
    pub const CONSTANTS_FILE: &'static str = "constants.txt";
    /// The `cfg` conditions a test function, a test module or a test file may carry, without
    /// spaces. Any other condition can compile a test out, so it fails `gated`.
    pub const ALLOWED_GATES: [&'static str; 5] = [
        "test",
        "target_os=\"linux\"",
        "feature=\"real-data\"",
        "feature=\"fixtures\"",
        "feature=\"testkit\"",
    ];
    /// The file of baseline tests that were retired, as `<name>  # <reason>`.
    pub const RETIRED_FILE: &'static str = "retired.txt";

    /// The pins of the crate called `crate_name` in `workspace`. A source file that does not parse
    /// is an error: it would otherwise hide its tests from every pin.
    pub fn of(workspace: &Workspace, crate_name: &str) -> Result<TestPins, String> {
        let mut files = Vec::new();
        for name in [crate_name.to_string(), format!("{crate_name}-fixtures")] {
            let tree = workspace.crate_named(&name);
            if tree.root().is_dir() {
                files.extend(
                    tree.files_for_pins()
                        .map_err(|failure| failure.to_string())?,
                );
            }
        }
        Ok(TestPins {
            root: workspace.crate_named(crate_name).root().to_path_buf(),
            crate_name: crate_name.to_string(),
            files,
        })
    }

    /// Pins over `files` that are not read from or written to disk.
    pub fn from_files(files: Vec<RustFile>) -> TestPins {
        TestPins::from_crate_files("", files)
    }

    /// Pins over `files` of the crate called `crate_name`, not read from or written to disk.
    pub fn from_crate_files(crate_name: &str, files: Vec<RustFile>) -> TestPins {
        TestPins {
            root: PathBuf::new(),
            crate_name: crate_name.to_string(),
            files,
        }
    }

    /// The name of every test function (one with a test attribute), sorted.
    pub fn test_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| file.facts().functions.iter())
            .filter(|function| function.test_attribute)
            .map(|function| function.name().to_string())
            .collect();
        names.sort();
        names
    }

    /// The signature of every assertion in test code, sorted.
    pub fn assertions(&self) -> Vec<String> {
        let mut signatures: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| file.facts().assertions.clone())
            .collect();
        signatures.sort();
        signatures
    }

    /// `<type> <value>` of every constant and static of test code, sorted.
    pub fn constants(&self) -> Vec<String> {
        let mut constants: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| file.facts().test_constants.clone())
            .collect();
        constants.sort();
        constants
    }

    /// Every disabled test: `<file> <owner>[<what>]`, sorted.
    pub fn disabled(&self) -> Vec<String> {
        let mut sites: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| {
                file.facts()
                    .disabled
                    .iter()
                    .map(|site| format!("{} {}[{}]", file.path(), site.owner, site.what))
            })
            .collect();
        sites.sort();
        sites
    }

    /// Every test function, test module, test file, statement or expression (`cfg!`, `cfg_attr`
    /// at any depth) with a `cfg` outside `ALLOWED_GATES`:
    /// `<file> <owner>[<condition>]`, sorted.
    pub fn gated(&self) -> Vec<String> {
        let mut sites: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| {
                file.facts()
                    .gates
                    .iter()
                    .filter(|site| !Self::ALLOWED_GATES.contains(&site.what.as_str()))
                    .map(|site| format!("{} {}[{}]", file.path(), site.owner, site.what))
            })
            .collect();
        sites.sort();
        sites.dedup();
        sites
    }

    /// Every allowed `cfg` that sits outside the scope it is allowed in: `real-data` only in a
    /// test file under `tests/real_*`, `fixtures` only in a `tests/` file of `stacker-ui`, and
    /// `testkit` only on the `testkit` module. `<file> <owner>[<condition>]`, sorted.
    pub fn misplaced_gates(&self) -> Vec<String> {
        let mut sites: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| {
                file.facts()
                    .gates
                    .iter()
                    .filter(|site| !self.in_scope(file.path(), &site.owner, &site.what))
                    .map(|site| format!("{} {}[{}]", file.path(), site.owner, site.what))
            })
            .collect();
        sites.sort();
        sites.dedup();
        sites
    }

    /// Whether the allowed gate `condition` may sit on `owner` in the file at `path`. A condition
    /// that is not scoped (`test`, `target_os="linux"`) may sit anywhere; one outside the
    /// allow-list is reported by `gated` instead.
    fn in_scope(&self, path: &str, owner: &str, condition: &str) -> bool {
        match condition {
            "feature=\"real-data\"" => path.starts_with("tests/real_"),
            "feature=\"fixtures\"" => self.crate_name == "stacker-ui" && path.starts_with("tests/"),
            "feature=\"testkit\"" => owner == "testkit",
            _ => true,
        }
    }

    /// The lines of `baseline` that `current` no longer holds, comparing as multisets: a name
    /// that was pinned twice must still occur twice.
    pub fn missing(baseline: &[String], current: &[String]) -> Vec<String> {
        let mut available: BTreeMap<&str, usize> = BTreeMap::new();
        for line in current {
            *available.entry(line.as_str()).or_default() += 1;
        }
        let mut missing = Vec::new();
        for line in baseline {
            match available.get_mut(line.as_str()) {
                Some(count) if *count > 0 => *count -= 1,
                _ => missing.push(line.clone()),
            }
        }
        missing
    }

    /// Checks `current` against the pin file `file_name`, after taking the retired names out of
    /// the baseline when `file_name` is the names file. The error says what was lost.
    pub fn check(&self, file_name: &str, current: &[String]) -> Result<(), String> {
        let path = self.root.join("code-rules").join(file_name);
        let Some(mut baseline) = Self::read_lines(&path) else {
            return self.write_missing(&path, current);
        };
        if file_name == Self::CONSTANTS_FILE {
            baseline = Self::normalised_constants(baseline);
        }
        if file_name == Self::NAMES_FILE {
            let retired_lines =
                Self::read_lines(&self.root.join("code-rules").join(Self::RETIRED_FILE))
                    .unwrap_or_default();
            let malformed = Self::malformed_reasons(&retired_lines);
            if !malformed.is_empty() {
                return Err(format!(
                    "a retired line needs a reason that starts with `renamed to `, `split into ` \
                     or `removed: `:\n  {}",
                    malformed.join("\n  ")
                ));
            }
            let unpinned = Self::unpinned_successors(&retired_lines, &baseline, current);
            if !unpinned.is_empty() {
                return Err(format!(
                    "a retired test names a successor that is not a current test pinned in {}; \
                     add the successor to the file in the commit that renames or splits:\n  {}",
                    path.display(),
                    unpinned.join("\n  ")
                ));
            }
            let retired = Self::retired_names(&self.root);
            baseline.retain(|name| !retired.contains(name));
        }
        let lost = Self::missing(&baseline, current);
        if lost.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{} of the lines pinned in {} are gone from the source; restore them (a deleted \
                 or weakened test is never the fix), or name a retired test in retired.txt with \
                 its reason:\n  {}",
                lost.len(),
                path.display(),
                lost.join("\n  ")
            ))
        }
    }

    /// The successor names a line of the retired file gives: the name after `renamed to`, or the
    /// comma-separated names after `split into` (up to a `(` that opens the reason).
    pub fn successors_of(line: &str) -> Vec<String> {
        let Some((_, reason)) = line.split_once('#') else {
            return Vec::new();
        };
        let reason = reason.trim();
        let names = if let Some(rest) = reason.strip_prefix("renamed to ") {
            rest.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string()
        } else if let Some(rest) = reason.strip_prefix("split into ") {
            rest.split(" (").next().unwrap_or_default().to_string()
        } else {
            return Vec::new();
        };
        names
            .split(',')
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect()
    }

    /// `lines` of the constants file with `&'static` written as `&`, so a pin written before
    /// the extractor dropped the lifetime still matches.
    pub fn normalised_constants(lines: Vec<String>) -> Vec<String> {
        lines
            .into_iter()
            .map(|line| line.replace("&'static", "&"))
            .collect()
    }

    /// The lines of the retired file whose reason (the text after `#`) does not start with
    /// `renamed to `, `split into ` or `removed: `.
    pub fn malformed_reasons(retired: &[String]) -> Vec<String> {
        retired
            .iter()
            .filter(|line| {
                let reason = line.split_once('#').map(|(_, reason)| reason.trim());
                !reason.is_some_and(|reason| {
                    ["renamed to ", "split into ", "removed: "]
                        .iter()
                        .any(|prefix| reason.starts_with(prefix))
                })
            })
            .cloned()
            .collect()
    }

    /// The successors of the `retired` lines that are not a name in `current`, or not a name in
    /// `pinned`. Each entry says which.
    pub fn unpinned_successors(
        retired: &[String],
        pinned: &[String],
        current: &[String],
    ) -> Vec<String> {
        let mut problems = Vec::new();
        for line in retired {
            for successor in Self::successors_of(line) {
                if !current.contains(&successor) {
                    problems.push(format!("`{successor}` is not a current test"));
                } else if !pinned.contains(&successor) {
                    problems.push(format!("`{successor}` is not in {}", Self::NAMES_FILE));
                }
            }
        }
        problems
    }

    /// The names the retired file lists.
    fn retired_names(root: &std::path::Path) -> Vec<String> {
        let path = root.join("code-rules").join(Self::RETIRED_FILE);
        Self::read_lines(&path)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|line| line.split_whitespace().next().map(str::to_string))
            .collect()
    }

    /// The non-empty lines of a pin file that are not comments, or `None` when it is missing.
    fn read_lines(path: &std::path::Path) -> Option<Vec<String>> {
        let text = std::fs::read_to_string(path).ok()?;
        Some(
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(str::to_string)
                .collect(),
        )
    }

    /// Writes the names, assertions and constants of these pins into
    /// `<crate_root>/code-rules/`, replacing the three files. This is how a stronger extractor
    /// regenerates the pins from the sources of the baseline commit. It refuses, writing nothing,
    /// when a file would lose a pinned line (a retired name excepted).
    pub fn write_pin_files(&self, crate_root: &std::path::Path) -> Result<(), String> {
        let folder = crate_root.join("code-rules");
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
        let files = [
            (Self::NAMES_FILE, self.test_names()),
            (Self::ASSERTIONS_FILE, self.assertions()),
            (Self::CONSTANTS_FILE, self.constants()),
        ];
        let retired = Self::retired_names(crate_root);
        for (file_name, lines) in &files {
            let mut existing = Self::read_lines(&folder.join(file_name)).unwrap_or_default();
            if *file_name == Self::CONSTANTS_FILE {
                existing = Self::normalised_constants(existing);
            }
            let kept: Vec<String> = existing
                .into_iter()
                .filter(|line| !(*file_name == Self::NAMES_FILE && retired.contains(line)))
                .collect();
            let lost = Self::missing(&kept, lines);
            if !lost.is_empty() {
                return Err(format!(
                    "writing {file_name} would drop {} pinned line(s); a loss is a hand edit with a \
                     reason, never a regeneration:\n  {}",
                    lost.len(),
                    lost.join("\n  ")
                ));
            }
        }
        for (file_name, lines) in files {
            let path = folder.join(file_name);
            let text = format!("# {file_name}\n{}\n", lines.join("\n"));
            std::fs::write(&path, text)
                .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        }
        Ok(())
    }

    /// A pin file that does not exist is written when `CODE_RULES_WRITE_ALLOWANCE` is set, and
    /// the check still fails so the new file is reviewed; otherwise it fails naming the file.
    fn write_missing(&self, path: &std::path::Path, current: &[String]) -> Result<(), String> {
        if std::env::var_os(WRITE_ALLOWANCE).is_none() {
            return Err(format!("pin file {} is missing", path.display()));
        }
        let heading = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let text = format!("# {heading}\n{}\n", current.join("\n"));
        let folder_made = path
            .parent()
            .is_none_or(|folder| std::fs::create_dir_all(folder).is_ok());
        if folder_made && std::fs::write(path, text).is_ok() {
            Err(format!(
                "wrote {} with {} line(s); review it and rerun without {WRITE_ALLOWANCE}",
                path.display(),
                current.len()
            ))
        } else {
            Err(format!("cannot write {}", path.display()))
        }
    }
}
