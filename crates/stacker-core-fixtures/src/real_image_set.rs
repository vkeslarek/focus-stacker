//! The user's real photos under `image_tests/` and the ground truth that labels them.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// The real photos the `real-data` tests read, and the grouping ground truth of `groups.json`.
pub struct RealImageSet;

impl RealImageSet {
    /// The grouping ground truth, labelled by the user (spec A14).
    const GROUND_TRUTH: &'static str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../stacker-core/tests/data/groups.json"
    );

    /// `FOCUS_STACKER_IMAGE_TESTS`, else `<workspace>/image_tests`. Fails, never skips, when the
    /// folder is missing.
    pub fn image_tests_directory() -> PathBuf {
        let directory = std::env::var_os("FOCUS_STACKER_IMAGE_TESTS")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../image_tests"));
        assert!(
            directory.is_dir(),
            "real-data tests need the CR3 files: {} is missing; set FOCUS_STACKER_IMAGE_TESTS or put the files in <workspace>/image_tests",
            directory.display()
        );
        directory
    }

    /// The first real CR3 file, `IMG_9712.CR3`; fails when it is missing.
    pub fn first_cr3() -> PathBuf {
        let path = Self::image_tests_directory().join("IMG_9712.CR3");
        assert!(path.is_file(), "missing real-data file {}", path.display());
        path
    }

    /// `(name, files)` per group of `groups.json`, the files in the order of the file. The file
    /// has a fixed shape, so it is read by scanning for `"name"` keys and quoted `.CR3` strings.
    pub fn ground_truth() -> Vec<(String, Vec<String>)> {
        let text = std::fs::read_to_string(Self::GROUND_TRUTH).expect("tests/data/groups.json");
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
                    .filter(|text| text.ends_with(".CR3"))
                    .cloned()
                    .collect();
                (all[0].clone(), files)
            })
            .collect()
    }

    /// `(name, files in capture order)` per group of `groups.json`: the files sorted by name.
    pub fn ground_truth_in_capture_order() -> Vec<(String, Vec<String>)> {
        Self::ground_truth()
            .into_iter()
            .map(|(name, mut files)| {
                files.sort();
                (name, files)
            })
            .collect()
    }

    /// `(name, files)` per group of `groups.json`, the files as a set.
    pub fn ground_truth_sets() -> Vec<(String, BTreeSet<String>)> {
        Self::ground_truth()
            .into_iter()
            .map(|(name, files)| (name, files.into_iter().collect()))
            .collect()
    }
}
