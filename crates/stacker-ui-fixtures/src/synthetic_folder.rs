//! Folders of synthetic frames the shell tests open.

use stacker_core::testkit::files::TestFiles;
use std::path::{Path, PathBuf};

/// Writes the synthetic frames a test opens.
pub struct SyntheticFolder;

impl SyntheticFolder {
    /// `count` identical 96 x 64 frames one second apart (one group when grouped).
    pub fn write_bracket(
        folder: &Path,
        prefix: &str,
        count: usize,
        base_time: i64,
    ) -> Vec<PathBuf> {
        (0..count)
            .map(|index| {
                let path = folder.join(format!("{prefix}{index}.png"));
                TestFiles::write_scene(&path, 7, 96, 64).unwrap();
                TestFiles::set_modified_time(&path, base_time + index as i64).unwrap();
                path
            })
            .collect()
    }

    /// `groups` brackets of four 480 x 320 frames in `folder` (large enough for the outlier
    /// metrics), named `g<group>_<frame>.png` and one second apart.
    pub fn write_big_groups(folder: &Path, groups: usize) {
        for group in 0..groups {
            for frame in 0..4 {
                let path = folder.join(format!("g{group}_{frame}.png"));
                TestFiles::write_scene(&path, 7, 480, 320).unwrap();
                TestFiles::set_modified_time(&path, 1_000 * (group as i64 + 1) + frame as i64)
                    .unwrap();
            }
        }
    }

    /// Overwrites the four frames of `group` with bytes that are not an image.
    pub fn corrupt_group(folder: &Path, group: usize) {
        for frame in 0..4 {
            std::fs::write(
                folder.join(format!("g{group}_{frame}.png")),
                b"not an image at all",
            )
            .unwrap();
        }
    }
}
