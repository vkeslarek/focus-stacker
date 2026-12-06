//! `ARCHITECTURE.md`: its tables, and the check that every type and entry method they name exists.

use std::collections::{BTreeMap, BTreeSet};

use crate::file::RustFile;
use crate::workspace::Workspace;

/// The names a crate declares: its types and traits, and the owner paths of its functions.
#[derive(Clone, Debug, Default)]
pub struct CrateIndex {
    types: BTreeSet<String>,
    functions: BTreeSet<String>,
}

impl CrateIndex {
    /// The index of the parsed `files` of one crate.
    pub fn of(files: &[RustFile]) -> CrateIndex {
        let mut index = CrateIndex::default();
        for file in files {
            let facts = file.facts();
            for path in facts
                .type_declarations
                .iter()
                .chain(&facts.trait_declarations)
            {
                index
                    .types
                    .insert(path.rsplit("::").next().unwrap_or(path).to_string());
            }
            for function in &facts.functions {
                index.functions.insert(function.path.clone());
            }
        }
        index
    }

    /// Whether the crate declares a struct, enum, union, alias or trait called `name`.
    pub fn has_type(&self, name: &str) -> bool {
        self.types.contains(name)
    }

    /// Whether the crate has a function whose owner path is `entry` or ends with `::entry`.
    pub fn has_function(&self, entry: &str) -> bool {
        let tail = format!("::{entry}");
        self.functions
            .iter()
            .any(|path| path == entry || path.ends_with(&tail))
    }
}

/// The tables of `ARCHITECTURE.md` and the checks over them.
pub struct ArchitectureDocument;

impl ArchitectureDocument {
    /// The file at the workspace root.
    pub const FILE: &'static str = "ARCHITECTURE.md";

    /// The heading of the table of stages.
    pub const STAGES: &'static str = "The path of the data";

    /// The heading of the table of entry chains.
    pub const CHAINS: &'static str = "Entry chains";

    /// Types of gpui and of the standard library that the input and output columns may name.
    const FOREIGN_TYPES: [&'static str; 4] = ["Div", "Path", "PathBuf", "Result"];

    /// The text of `ARCHITECTURE.md` in `workspace`.
    pub fn read(workspace: &Workspace) -> Result<String, String> {
        std::fs::read_to_string(workspace.root().join(Self::FILE))
            .map_err(|error| format!("cannot read {}: {error}", Self::FILE))
    }

    /// The rows of the first table under the `## heading` of `text`, as trimmed cells with the
    /// backticks removed. The header and the separator rows are left out.
    pub fn table(text: &str, heading: &str) -> Vec<Vec<String>> {
        let marker = format!("## {heading}");
        let mut inside = false;
        let mut rows = Vec::new();
        for line in text.lines() {
            if line.starts_with("## ") {
                inside = line.trim() == marker;
            } else if inside && line.starts_with('|') {
                let cells: Vec<String> = line
                    .trim()
                    .trim_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().replace('`', ""))
                    .collect();
                rows.push(cells);
            }
        }
        // The first row is the header and the second the separator.
        rows.into_iter().skip(2).collect()
    }

    /// The index of every crate of `workspace`, by crate name.
    pub fn index_of(workspace: &Workspace) -> Result<BTreeMap<String, CrateIndex>, String> {
        let mut indexes = BTreeMap::new();
        for tree in workspace.crates() {
            let files = tree.files().map_err(|failure| failure.to_string())?;
            indexes.insert(tree.name(), CrateIndex::of(&files));
        }
        Ok(indexes)
    }

    /// Fails with every problem of the stage table of the real `ARCHITECTURE.md`.
    pub fn check_stage_owners(workspace: &Workspace) -> Result<(), String> {
        let text = Self::read(workspace)?;
        let problems = Self::stage_problems(&text, &Self::index_of(workspace)?);
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("\n"))
        }
    }

    /// Every problem of the stage table of `text`: an owning type or entry method that the crate
    /// of its row does not declare, a type of the input or output column that no crate declares,
    /// or a table with no rows.
    pub fn stage_problems(text: &str, indexes: &BTreeMap<String, CrateIndex>) -> Vec<String> {
        let rows = Self::table(text, Self::STAGES);
        if rows.is_empty() {
            return vec![format!("{} has no stage table", Self::FILE)];
        }
        let mut problems = Vec::new();
        for row in rows {
            let [stage, crate_name, entry, owner, input, output] = &row[..] else {
                problems.push(format!("a stage row does not have six columns: {row:?}"));
                continue;
            };
            let Some(index) = indexes.get(crate_name) else {
                problems.push(format!("stage `{stage}`: no crate called `{crate_name}`"));
                continue;
            };
            if !index.has_type(owner) {
                problems.push(format!(
                    "stage `{stage}`: the owning type `{owner}` does not exist in `{crate_name}`"
                ));
            }
            if !index.has_function(entry) {
                problems.push(format!(
                    "stage `{stage}`: the entry method `{entry}` does not exist in `{crate_name}`"
                ));
            }
            for name in Self::type_names(input).chain(Self::type_names(output)) {
                let known = Self::FOREIGN_TYPES.contains(&name.as_str())
                    || indexes.values().any(|other| other.has_type(&name));
                if !known {
                    problems.push(format!(
                        "stage `{stage}`: the type `{name}` is not declared in any crate"
                    ));
                }
            }
        }
        problems
    }

    /// The capitalised words of `cell`: the type names it mentions.
    fn type_names(cell: &str) -> impl Iterator<Item = String> + '_ {
        cell.split(|character: char| !character.is_alphanumeric() && character != '_')
            .filter(|word| word.chars().next().is_some_and(char::is_uppercase))
            .map(str::to_string)
    }
}
