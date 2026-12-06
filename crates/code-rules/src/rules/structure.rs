//! The structure rules: `impl_location` and `single_implementer_traits`.

use std::collections::BTreeMap;

use crate::file::RustFile;
use crate::rule::{Finding, Rule};

/// Rule `impl_location`: a finding is an inherent `impl` outside the file that declares its type
/// and outside the directory that file opens (`a/b.rs` opens `a/b/`, `a/b/mod.rs` opens `a/b/`).
pub struct ImplLocation;

impl ImplLocation {
    /// Whether an `impl` in `impl_file` is at home for a type declared in `declared_file`.
    fn is_at_home(declared_file: &str, impl_file: &str) -> bool {
        if declared_file == impl_file {
            return true;
        }
        let (folder, name) = declared_file
            .rsplit_once('/')
            .unwrap_or(("", declared_file));
        let opened = match name {
            "mod.rs" | "lib.rs" | "main.rs" => format!("{folder}/"),
            _ => format!("{}/", declared_file.trim_end_matches(".rs")),
        };
        impl_file.starts_with(&opened)
    }
}

impl Rule for ImplLocation {
    fn name(&self) -> &str {
        "impl_location"
    }

    fn crate_findings(&self, files: &[RustFile]) -> Vec<Finding> {
        let mut declared: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for file in files {
            for path in &file.facts().type_declarations {
                let name = path.rsplit("::").next().unwrap_or(path);
                declared.entry(name).or_default().push(file.path());
            }
        }
        let mut findings = Vec::new();
        for file in files {
            for block in file
                .facts()
                .impls
                .iter()
                .filter(|block| block.trait_name.is_none())
            {
                let Some(homes) = declared.get(block.type_name.as_str()) else {
                    continue;
                };
                if !homes.iter().any(|home| Self::is_at_home(home, file.path())) {
                    findings.push(Finding::new(
                        file,
                        block.path.clone(),
                        "move the impl into the file that declares the type, or below its directory",
                    ));
                }
            }
        }
        findings
    }
}

/// Rule `single_implementer_traits`: a finding is a trait declared in the crate that fewer than
/// two `impl Trait for Type` blocks of the crate implement.
pub struct SingleImplementerTraits;

impl Rule for SingleImplementerTraits {
    fn name(&self) -> &str {
        "single_implementer_traits"
    }

    fn crate_findings(&self, files: &[RustFile]) -> Vec<Finding> {
        let mut implementers: BTreeMap<&str, usize> = BTreeMap::new();
        for file in files {
            for block in &file.facts().impls {
                if let Some(name) = &block.trait_name {
                    *implementers.entry(name.as_str()).or_default() += 1;
                }
            }
        }
        let mut findings = Vec::new();
        for file in files {
            for path in &file.facts().trait_declarations {
                let name = path.rsplit("::").next().unwrap_or(path);
                let count = implementers.get(name).copied().unwrap_or(0);
                if count < 2 {
                    findings.push(Finding::new(
                        file,
                        path.clone(),
                        format!("{count} implementer(s); remove the trait or give it a second one that earns it"),
                    ));
                }
            }
        }
        findings
    }
}
