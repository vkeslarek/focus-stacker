#![cfg(feature = "real-data")]
//! Automatic grouping on the user's 133 real CR3 files against the ground
//! truth in `groups.json` (GRP-01, AD-005). Fails, never skips, when the
//! files are missing.

use stacker_core::grouping::GroupingItem;
use stacker_core::grouping::group_automatically;
use stacker_core::grouping::verify::SiftVerifier;
use stacker_core::io::meta::read_meta;
use stacker_core::io::thumb::load_thumbnail;
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::library::ItemId;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// The grouping ground truth, labelled by the user (spec A14).
const GROUND_TRUTH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/groups.json");

fn image_tests_dir() -> PathBuf {
    let dir = std::env::var_os("FOCUS_STACKER_IMAGE_TESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../image_tests"));
    assert!(
        dir.is_dir(),
        "real-data tests need the CR3 files: {} is missing; set FOCUS_STACKER_IMAGE_TESTS or put the files in <workspace>/image_tests",
        dir.display()
    );
    dir
}

/// `(name, files)` per group of `groups.json`. The file has a fixed shape,
/// so it is read by scanning for `"name"` keys and quoted `.CR3` strings.
fn ground_truth() -> Vec<(String, BTreeSet<String>)> {
    let text = std::fs::read_to_string(GROUND_TRUTH).expect("tests/data/groups.json");
    let strings = |chunk: &str| -> Vec<String> {
        chunk
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    text.split("\"name\"")
        .skip(1)
        .map(|chunk| {
            let all = strings(chunk);
            let files = all
                .iter()
                .filter(|s| s.ends_with(".CR3"))
                .cloned()
                .collect();
            (all[0].clone(), files)
        })
        .collect()
}

#[test]
fn real_grouping_matches_ground_truth() {
    let dir = image_tests_dir();
    let truth = ground_truth();
    let sizes: Vec<usize> = truth.iter().map(|(_, f)| f.len()).collect();
    assert_eq!(
        sizes,
        vec![29, 24, 22, 27, 31],
        "groups.json sizes (IMG1..IMG5)"
    );

    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cr3")))
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 133, "CR3 files in {}", dir.display());

    let items: Vec<GroupingItem> = paths
        .iter()
        .enumerate()
        .map(|(i, p)| GroupingItem {
            id: ItemId(i as u32),
            path: p.clone(),
            meta: read_meta(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())),
            thumb: Arc::new(
                load_thumbnail(p, 256).unwrap_or_else(|e| panic!("{}: {e}", p.display())),
            ),
        })
        .collect();

    let groups = group_automatically(
        &items,
        &SiftVerifier::new(),
        &|_: Progress| {},
        &CancelToken::new(),
    )
    .expect("grouping");

    let name_of = |id: &ItemId| {
        paths[id.0 as usize]
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    let produced: BTreeSet<BTreeSet<String>> = groups
        .iter()
        .map(|g| g.iter().map(name_of).collect())
        .collect();
    let expected: BTreeSet<BTreeSet<String>> = truth.iter().map(|(_, f)| f.clone()).collect();

    let grouped: usize = groups.iter().map(Vec::len).sum();
    assert_eq!(grouped, 133, "{} files left ungrouped", 133 - grouped);
    for (name, files) in &truth {
        assert!(
            produced.contains(files),
            "{name} ({} files) is not one produced group; produced sizes {:?}",
            files.len(),
            groups.iter().map(Vec::len).collect::<Vec<_>>()
        );
    }
    assert_eq!(produced, expected);
}
