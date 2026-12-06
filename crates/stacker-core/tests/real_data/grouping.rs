//! Automatic grouping on the user's 133 real CR3 files against the ground
//! truth in `groups.json` (GRP-01, AD-005). Fails, never skips, when the
//! files are missing.

use stacker_core::grouping::AutomaticGrouping;
use stacker_core::grouping::GroupingItem;
use stacker_core::grouping::verify::SiftVerifier;
use stacker_core::io::metadata::FrameMetadata;
use stacker_core::io::thumbnail::ThumbnailLoader;
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::library::ItemId;
use stacker_core_fixtures::RealImageSet;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

/// Automatic grouping of the 133 real files gives the five groups of the ground truth and leaves no file ungrouped.
#[test]
fn real_grouping_matches_ground_truth() {
    let directory = RealImageSet::image_tests_directory();
    let truth = RealImageSet::ground_truth_sets();
    let sizes: Vec<usize> = truth.iter().map(|(_, files)| files.len()).collect();
    assert_eq!(
        sizes,
        vec![29, 24, 22, 27, 31],
        "groups.json sizes (IMG1..IMG5)"
    );

    let mut paths: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("cr3"))
        })
        .collect();
    paths.sort();
    assert_eq!(paths.len(), 133, "CR3 files in {}", directory.display());

    let items: Vec<GroupingItem> = paths
        .iter()
        .enumerate()
        .map(|(index, path)| GroupingItem {
            id: ItemId(index as u32),
            path: path.clone(),
            metadata: FrameMetadata::read(path)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display())),
            thumbnail: Arc::new(
                ThumbnailLoader::load(path, 256)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display())),
            ),
        })
        .collect();

    let groups = AutomaticGrouping::run(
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
        .map(|group| group.iter().map(name_of).collect())
        .collect();
    let expected: BTreeSet<BTreeSet<String>> =
        truth.iter().map(|(_, files)| files.clone()).collect();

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
