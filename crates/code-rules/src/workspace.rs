//! The workspace on disk: its member crates and their source files.

use std::path::{Path, PathBuf};

use crate::allowance::Allowance;
use crate::file::{ParseFailure, RustFile};

/// The cargo workspace that holds the guards.
pub struct Workspace {
    root: PathBuf,
}

impl Workspace {
    /// The workspace this crate belongs to, found from `CARGO_MANIFEST_DIR`.
    pub fn locate() -> Workspace {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = manifest
            .parent()
            .and_then(Path::parent)
            .unwrap_or(manifest)
            .to_path_buf();
        Workspace { root }
    }

    /// A workspace at `root`.
    pub fn at(root: PathBuf) -> Workspace {
        Workspace { root }
    }

    /// The root folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The `members` of the root `Cargo.toml`, as written (`crates/stacker-core`).
    pub fn member_paths(&self) -> Vec<String> {
        let manifest = std::fs::read_to_string(self.root.join("Cargo.toml")).unwrap_or_default();
        let Some(start) = manifest.find("members") else {
            return Vec::new();
        };
        let rest = &manifest[start..];
        let (Some(open), Some(close)) = (rest.find('['), rest.find(']')) else {
            return Vec::new();
        };
        rest[open + 1..close]
            .split(',')
            .map(|entry| entry.trim().trim_matches('"').to_string())
            .filter(|entry| !entry.is_empty())
            .collect()
    }

    /// The crates that are workspace members, in manifest order.
    pub fn crates(&self) -> Vec<SourceTree> {
        self.member_paths()
            .into_iter()
            .map(|member| SourceTree::at(self.root.join(member)))
            .collect()
    }

    /// The crate folders found on disk under `crates/`, member or not, sorted.
    pub fn crate_folders_on_disk(&self) -> Vec<String> {
        let mut found = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.root.join("crates")) {
            for entry in entries.flatten() {
                if entry.path().join("Cargo.toml").is_file() {
                    found.push(format!("crates/{}", entry.file_name().to_string_lossy()));
                }
            }
        }
        found.sort();
        found
    }

    /// The crate called `name`.
    pub fn crate_named(&self, name: &str) -> SourceTree {
        SourceTree::at(self.root.join("crates").join(name))
    }
}

/// The source of one crate: `src/`, `tests/`, `examples/` and `build.rs`.
pub struct SourceTree {
    root: PathBuf,
}

impl SourceTree {
    /// The crate at `root`.
    pub fn at(root: PathBuf) -> SourceTree {
        SourceTree { root }
    }

    /// The crate folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The crate's name, which is its folder name.
    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default()
    }

    /// Whether this is a fixtures crate (`<crate>-fixtures`), whose code is all test support.
    pub fn is_fixtures(&self) -> bool {
        self.name().ends_with("-fixtures")
    }

    /// The path of the allowance file of `rule` for this crate.
    pub fn allowance_path(&self, rule: &str) -> PathBuf {
        Allowance::path_of(&self.root, rule)
    }

    /// The relative paths of every `.rs` file of the crate, sorted, with forward slashes.
    pub fn file_paths(&self) -> Vec<String> {
        let mut found = Vec::new();
        for folder in ["src", "tests", "examples"] {
            self.collect(&self.root.join(folder), &mut found);
        }
        if self.root.join("build.rs").is_file() {
            found.push("build.rs".to_string());
        }
        found.sort();
        found
    }

    /// Parses every source file; the first file that cannot be read or parsed is the failure.
    pub fn files(&self) -> Result<Vec<RustFile>, ParseFailure> {
        self.parse(false)
    }

    /// Parses every source file for the test pins, which count `src/testkit/` as test code.
    pub fn files_for_pins(&self) -> Result<Vec<RustFile>, ParseFailure> {
        self.parse(true)
    }

    /// Parses every source file; `testkit_is_test` marks the testkit files as test code.
    fn parse(&self, testkit_is_test: bool) -> Result<Vec<RustFile>, ParseFailure> {
        let mut files = Vec::new();
        for path in self.file_paths() {
            let source =
                std::fs::read_to_string(self.root.join(&path)).map_err(|error| ParseFailure {
                    file: path.clone(),
                    message: error.to_string(),
                })?;
            let whole_file_is_test = RustFile::is_test_path(&path)
                || self.is_fixtures()
                || (testkit_is_test && RustFile::is_testkit_path(&path));
            files.push(RustFile::from_source_marked(
                &path,
                &source,
                whole_file_is_test,
            )?);
        }
        Ok(files)
    }

    /// Adds the relative path of every `.rs` file under `folder` to `found`.
    fn collect(&self, folder: &Path, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                self.collect(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && let Ok(relative) = path.strip_prefix(&self.root)
            {
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}
