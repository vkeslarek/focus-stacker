//! The arrows between the workspace's crates, as the design draws them.

use std::collections::{BTreeMap, BTreeSet};

use crate::workspace::Workspace;

/// The internal dependencies one manifest declares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrows {
    /// The workspace crates in `[dependencies]` and `[build-dependencies]`.
    pub dependencies: BTreeSet<String>,
    /// The workspace crates in `[dev-dependencies]`.
    pub development: BTreeSet<String>,
}

/// The arrow table of the design and the comparison of each manifest with it.
pub struct DependencyArrows;

impl DependencyArrows {
    /// For each crate: its internal `[dependencies]`, then its internal `[dev-dependencies]`.
    /// `code-rules` is a leaf. `ui-kit` has its fixtures crate as its only dev-dependency.
    /// `stacker-ui` has its fixtures crate and `stacker-core` (which turns the `testkit` feature
    /// on for its tests) as dev-dependencies; the fixtures crate depends back on `stacker-ui`,
    /// which cargo allows between a crate and its dev-dependency.
    /// `stacker-core` has its fixtures crate and itself as dev-dependencies: the self-arrow only
    /// turns its `testkit` feature on for its tests.
    pub const TABLE: [(
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
    ); 7] = [
        ("code-rules", &[], &[]),
        (
            "stacker-core",
            &[],
            &["stacker-core", "stacker-core-fixtures"],
        ),
        ("stacker-core-fixtures", &["stacker-core"], &[]),
        (
            "stacker-ui",
            &["stacker-core", "ui-kit"],
            &["stacker-core", "stacker-ui-fixtures"],
        ),
        (
            "stacker-ui-fixtures",
            &[
                "stacker-core",
                "stacker-core-fixtures",
                "stacker-ui",
                "ui-kit",
                "ui-kit-fixtures",
            ],
            &[],
        ),
        ("ui-kit", &[], &["ui-kit-fixtures"]),
        ("ui-kit-fixtures", &[], &[]),
    ];

    /// The arrows `manifest` declares towards the crates called `members`. It reads the plain
    /// form, the inline table, dotted keys (`ui-kit.path = ".."`, `x.workspace = true`), the
    /// table form (`[dependencies.name]`) and `package = ".."` renames.
    pub fn declared_in(manifest: &str, members: &[String]) -> Arrows {
        let mut arrows = Arrows::default();
        let mut section = String::new();
        let mut declared: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
        for line in manifest.lines().map(str::trim) {
            if let Some(header) = line.strip_prefix('[') {
                section = header.trim_end_matches(']').trim_matches('[').to_string();
                // The table form: `[dependencies.name]`.
                if let Some((kind, name)) = section.rsplit_once('.') {
                    declared
                        .entry((kind.to_string(), Self::bare(name)))
                        .or_default();
                }
            } else if let Some((key, value)) = line.split_once('=') {
                Self::read_entry(&section, key.trim(), value.trim(), &mut declared);
            }
        }
        for ((kind, name), package) in declared {
            Self::add(
                &mut arrows,
                &kind,
                package.as_deref().unwrap_or(&name),
                members,
            );
        }
        arrows
    }

    /// Reads one `key = value` line of `section` into `declared`: a dependency entry, or the
    /// `package` key of the dependency whose table is open.
    fn read_entry(
        section: &str,
        key: &str,
        value: &str,
        declared: &mut BTreeMap<(String, String), Option<String>>,
    ) {
        if let Some((kind, name)) = section.rsplit_once('.')
            && Self::is_dependency_section(kind)
        {
            if key == "package" {
                declared.insert(
                    (kind.to_string(), Self::bare(name)),
                    Some(Self::bare(value)),
                );
            }
            return;
        }
        let (name, rest) = key.split_once('.').unwrap_or((key, ""));
        let entry = declared
            .entry((section.to_string(), Self::bare(name)))
            .or_default();
        if rest == "package" {
            *entry = Some(Self::bare(value));
        } else if let Some(package) = Self::inline_package(value) {
            *entry = Some(package);
        }
    }

    /// The `package = ".."` of an inline table such as `{ package = "x", path = ".." }`.
    fn inline_package(value: &str) -> Option<String> {
        let (_, after) = value.split_once("package")?;
        let (_, quoted) = after.trim_start().strip_prefix('=')?.split_once('"')?;
        let (package, _) = quoted.split_once('"')?;
        Some(package.to_string())
    }

    /// `text` without its quotes and spaces.
    fn bare(text: &str) -> String {
        text.trim().trim_matches('"').to_string()
    }

    /// Whether `section` lists dependencies of any kind.
    fn is_dependency_section(section: &str) -> bool {
        ["dependencies", "build-dependencies", "dev-dependencies"]
            .iter()
            .any(|kind| section == *kind || section.ends_with(&format!(".{kind}")))
    }

    /// Adds `name` to the right set of `arrows` when `section` lists dependencies and `name` is a
    /// workspace member.
    fn add(arrows: &mut Arrows, section: &str, name: &str, members: &[String]) {
        if !members.iter().any(|member| member == name) {
            return;
        }
        if section == "dev-dependencies" || section.ends_with(".dev-dependencies") {
            arrows.development.insert(name.to_string());
        } else if section == "dependencies"
            || section == "build-dependencies"
            || section.ends_with(".dependencies")
            || section.ends_with(".build-dependencies")
        {
            arrows.dependencies.insert(name.to_string());
        }
    }

    /// The arrows the design allows for `crate_name`; none for a crate the table does not list.
    pub fn design_of(crate_name: &str) -> Arrows {
        let row = Self::TABLE.iter().find(|row| row.0 == crate_name);
        let names = |list: Option<&&[&str]>| -> BTreeSet<String> {
            list.map(|names| names.iter().map(|name| name.to_string()).collect())
                .unwrap_or_default()
        };
        Arrows {
            dependencies: names(row.map(|row| &row.1)),
            development: names(row.map(|row| &row.2)),
        }
    }

    /// Compares the arrows of `crate_name` with the design. The error names both crates of each
    /// arrow that is missing or that the design does not draw.
    pub fn compare(crate_name: &str, declared: &Arrows) -> Result<(), String> {
        let design = Self::design_of(crate_name);
        let mut text = String::new();
        for (kind, found, allowed) in [
            ("dependency", &declared.dependencies, &design.dependencies),
            ("dev-dependency", &declared.development, &design.development),
        ] {
            for other in found.difference(allowed) {
                text.push_str(&format!(
                    "  {crate_name} -> {other} ({kind}) is not an arrow of the design; \
                     change the design and ARCHITECTURE.md first\n"
                ));
            }
            for other in allowed.difference(found) {
                text.push_str(&format!(
                    "  {crate_name} -> {other} ({kind}) is in the design but not in the manifest\n"
                ));
            }
        }
        if text.is_empty() { Ok(()) } else { Err(text) }
    }

    /// Checks every member of `workspace`, and that the table lists exactly the members.
    pub fn check(workspace: &Workspace) -> Result<(), String> {
        let trees = workspace.crates();
        let members: Vec<String> = trees.iter().map(|tree| tree.name()).collect();
        let mut text = String::new();
        for tree in &trees {
            let manifest =
                std::fs::read_to_string(tree.root().join("Cargo.toml")).unwrap_or_default();
            let declared = Self::declared_in(&manifest, &members);
            if let Err(failure) = Self::compare(&tree.name(), &declared) {
                text.push_str(&failure);
            }
        }
        for row in Self::TABLE {
            if !members.iter().any(|member| member == row.0) {
                text.push_str(&format!(
                    "  the table lists {}, which is not a member\n",
                    row.0
                ));
            }
        }
        if text.is_empty() { Ok(()) } else { Err(text) }
    }
}
