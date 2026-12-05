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

    /// The pins of the crate called `crate_name` in `workspace`.
    pub fn of(workspace: &Workspace, crate_name: &str) -> TestPins {
        let mut files = Vec::new();
        for name in [crate_name.to_string(), format!("{crate_name}-fixtures")] {
            let tree = workspace.crate_named(&name);
            if tree.root().is_dir() {
                files.extend(tree.files_for_pins().unwrap_or_default());
            }
        }
        TestPins {
            root: workspace.crate_named(crate_name).root().to_path_buf(),
            files,
        }
    }

    /// Pins over `files` that are not read from or written to disk.
    pub fn from_files(files: Vec<RustFile>) -> TestPins {
        TestPins {
            root: PathBuf::new(),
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

    /// Every test function, test module or test file with a `cfg` outside `ALLOWED_GATES`:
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
        sites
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
        if file_name == Self::NAMES_FILE {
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
    /// regenerates the pins from the sources of the baseline commit.
    pub fn write_pin_files(&self, crate_root: &std::path::Path) -> Result<(), String> {
        let folder = crate_root.join("code-rules");
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
        let files = [
            (Self::NAMES_FILE, self.test_names()),
            (Self::ASSERTIONS_FILE, self.assertions()),
            (Self::CONSTANTS_FILE, self.constants()),
        ];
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
