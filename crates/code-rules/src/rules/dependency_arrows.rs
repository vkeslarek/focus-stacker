//! The arrows between the workspace's crates, as the design draws them.

use std::collections::BTreeSet;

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
    /// `ui-kit` and `code-rules` are leaves; `stacker-core` has its fixtures crate as a dev-dependency.
    pub const TABLE: [(
        &'static str,
        &'static [&'static str],
        &'static [&'static str],
    ); 5] = [
        ("code-rules", &[], &[]),
        ("stacker-core", &[], &["stacker-core-fixtures"]),
        ("stacker-core-fixtures", &["stacker-core"], &[]),
        ("stacker-ui", &["stacker-core", "ui-kit"], &["stacker-core"]),
        ("ui-kit", &[], &[]),
    ];

    /// The arrows `manifest` declares towards the crates called `members`.
    pub fn declared_in(manifest: &str, members: &[String]) -> Arrows {
        let mut arrows = Arrows::default();
        let mut section = String::new();
        for line in manifest.lines().map(str::trim) {
            if let Some(header) = line.strip_prefix('[') {
                section = header.trim_end_matches(']').trim_matches('[').to_string();
                // The table form: `[dependencies.name]`.
                if let Some((kind, name)) = section.rsplit_once('.') {
                    Self::add(&mut arrows, kind, name.trim(), members);
                }
                continue;
            }
            if let Some((name, _)) = line.split_once('=') {
                Self::add(
                    &mut arrows,
                    &section,
                    name.trim().trim_matches('"'),
                    members,
                );
            }
        }
        arrows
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
            // A crate that lists itself as a dev-dependency only turns one of its features on.
            for other in found
                .difference(allowed)
                .filter(|other| *other != crate_name)
            {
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
