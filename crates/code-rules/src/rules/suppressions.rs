//! The rules about suppressed lints, macro definitions and module names.

use crate::file::RustFile;
use crate::rule::{Finding, Rule};

/// Rule `lint_suppressions`: a finding is any `#[allow]`, `#![allow]` or `#[expect]`, listed with
/// its lint names. File-scope attributes and `too_many_arguments` are never permanent.
pub struct LintSuppressions;

impl Rule for LintSuppressions {
    fn name(&self) -> &str {
        "lint_suppressions"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .suppressions
            .iter()
            .map(|suppression| {
                let item = format!("{}[{}]", suppression.owner, suppression.lints.join(","));
                Finding::new(
                    file,
                    item,
                    "fix the cause of the lint instead of silencing it",
                )
            })
            .collect()
    }

    fn starting_reason(&self, finding: &Finding) -> Option<String> {
        if finding.item.starts_with("(file)") {
            Some("debt: never permanent, a file-scope suppression".to_string())
        } else if finding.item.contains("too_many_arguments") {
            Some("debt: never permanent, group the parameters in a type".to_string())
        } else {
            None
        }
    }
}

/// Rule `macro_definitions`: a finding is a `macro_rules!` definition, or a manifest that sets
/// `proc-macro = true`.
pub struct MacroDefinitions;

impl Rule for MacroDefinitions {
    fn name(&self) -> &str {
        "macro_definitions"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .macro_definitions
            .iter()
            .map(|path| Finding::new(file, path.clone(), "write the code out, or use a trait"))
            .collect()
    }

    fn manifest_findings(&self, manifest: &str) -> Vec<Finding> {
        let declares_proc_macro = manifest.lines().any(|line| {
            let compact: String = line
                .split('#')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            compact == "proc-macro=true" || compact == "proc_macro=true"
        });
        if declares_proc_macro {
            vec![Finding::at(
                "Cargo.toml",
                "(proc-macro)",
                "a proc-macro crate generates code; write the code out instead",
            )]
        } else {
            Vec::new()
        }
    }
}

/// Rule `forbidden_module_names`: a finding is a file or module named `utils`, `helpers`,
/// `misc` or `common`.
pub struct ForbiddenModuleNames;

impl ForbiddenModuleNames {
    /// The module names the rules forbid.
    const FORBIDDEN: [&'static str; 4] = ["utils", "helpers", "misc", "common"];

    /// Whether `name` is one of the forbidden module names.
    fn is_forbidden(name: &str) -> bool {
        Self::FORBIDDEN.contains(&name)
    }
}

impl Rule for ForbiddenModuleNames {
    fn name(&self) -> &str {
        "forbidden_module_names"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        let mut findings = Vec::new();
        let mut parts: Vec<&str> = file.path().split('/').collect();
        let last = parts.pop().unwrap_or("");
        let stem = last.strip_suffix(".rs").unwrap_or(last);
        let named_by_folder = stem == "mod" || stem == "main";
        let file_name = if named_by_folder {
            parts.last().copied().unwrap_or("")
        } else {
            stem
        };
        if Self::is_forbidden(file_name) {
            findings.push(Finding::new(
                file,
                "(file)",
                "name the module for what it holds",
            ));
        }
        for module in &file.facts().modules {
            let name = module.rsplit("::").next().unwrap_or(module);
            if Self::is_forbidden(name) {
                findings.push(Finding::new(
                    file,
                    module.clone(),
                    "name the module for what it holds",
                ));
            }
        }
        findings
    }
}
