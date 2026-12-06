//! The header of a crate's `lib.rs`: purpose, module map and data path.

use std::collections::BTreeSet;

use syn::{Expr, ExprLit, Item, Lit, Meta};

use crate::workspace::Workspace;

/// The check of the `//!` header of every crate root. It has three sections: `# Purpose`,
/// `# Module map` (one `- `name`: …` line for each module the root declares) and `# Data path`
/// (an arrow chain from the input type to the output type).
pub struct CrateHeader;

impl CrateHeader {
    /// The sections a header must have, in order.
    pub const SECTIONS: [&'static str; 3] = ["Purpose", "Module map", "Data path"];

    /// Reads `src/lib.rs` of every crate of `workspace`; the error lists every problem found,
    /// each naming its crate.
    pub fn check(workspace: &Workspace) -> Result<(), String> {
        let mut problems = Vec::new();
        for tree in workspace.crates() {
            let path = tree.root().join("src/lib.rs");
            let source = std::fs::read_to_string(&path).unwrap_or_default();
            for problem in Self::problems(&source) {
                problems.push(format!("{}: {problem}", tree.name()));
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    /// Every problem of the header of the crate root `source`: a missing section, a module the
    /// root declares that the map does not name, a module the map names that the root does not
    /// declare, or a data path without an arrow.
    pub fn problems(source: &str) -> Vec<String> {
        let tree = match syn::parse_file(source) {
            Ok(tree) => tree,
            Err(error) => return vec![format!("the crate root does not parse: {error}")],
        };
        let sections = Self::sections(&Self::header_lines(&tree.attrs));
        let mut problems = Vec::new();
        for name in Self::SECTIONS {
            match sections.iter().find(|(title, _)| title == name) {
                None => problems.push(format!("the header has no `# {name}` section")),
                Some((_, body)) if body.iter().all(|line| line.trim().is_empty()) => {
                    problems.push(format!("the `# {name}` section is empty"));
                }
                Some(_) => {}
            }
        }
        let indices: Vec<Option<usize>> = Self::SECTIONS
            .iter()
            .map(|name| sections.iter().position(|(title, _)| title == name))
            .collect();
        if indices.iter().all(Option::is_some) && !indices.is_sorted() {
            problems.push(
                "the sections are not in the order Purpose, Module map, Data path".to_string(),
            );
        }
        let declared: BTreeSet<String> = tree
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Mod(module) => Some(module.ident.to_string()),
                _ => None,
            })
            .collect();
        if let Some((_, body)) = sections.iter().find(|(title, _)| title == "Module map") {
            let mapped = Self::mapped_modules(body);
            for name in declared.difference(&mapped) {
                problems.push(format!("the module map does not name the module `{name}`"));
            }
            for name in mapped.difference(&declared) {
                problems.push(format!(
                    "the module map names `{name}`, which the root does not declare"
                ));
            }
        }
        if let Some((_, body)) = sections.iter().find(|(title, _)| title == "Data path")
            && !body.is_empty()
            && !body.iter().any(|line| line.contains('→'))
        {
            problems.push("the data path has no arrow from input to output".to_string());
        }
        problems
    }

    /// The text lines of the inner doc comments, without the comment marker.
    fn header_lines(attributes: &[syn::Attribute]) -> Vec<String> {
        let mut lines = Vec::new();
        for attribute in attributes {
            if let Meta::NameValue(pair) = &attribute.meta
                && pair.path.is_ident("doc")
                && let Expr::Lit(ExprLit {
                    lit: Lit::Str(text),
                    ..
                }) = &pair.value
            {
                for line in text.value().lines() {
                    lines.push(line.strip_prefix(' ').unwrap_or(line).to_string());
                }
            }
        }
        lines
    }

    /// The `# Title` sections of a header: each title with the lines below it.
    fn sections(lines: &[String]) -> Vec<(String, Vec<String>)> {
        let mut sections: Vec<(String, Vec<String>)> = Vec::new();
        for line in lines {
            if let Some(title) = line.strip_prefix("# ") {
                sections.push((title.trim().to_string(), Vec::new()));
            } else if let Some((_, body)) = sections.last_mut() {
                body.push(line.clone());
            }
        }
        sections
    }

    /// The module names of the `- `name`: …` lines of a module map.
    fn mapped_modules(body: &[String]) -> BTreeSet<String> {
        body.iter()
            .filter_map(|line| {
                let rest = line.trim_start().strip_prefix("- `")?;
                let (name, _) = rest.split_once('`')?;
                Some(name.to_string())
            })
            .collect()
    }
}
