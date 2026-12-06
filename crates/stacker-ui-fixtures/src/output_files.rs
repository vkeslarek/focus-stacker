//! The files a test reads back from a folder.

use std::path::{Path, PathBuf};

/// Lists the files a run left in a folder.
pub struct OutputFiles;

impl OutputFiles {
    /// Every file name in `folder`, sorted.
    pub fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The `.tif` and `.tiff` files directly in `folder/stacked`, or none when it does not exist.
    pub fn stacked_tiffs(folder: &Path) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(folder.join("stacked")) else {
            return Vec::new();
        };
        entries
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                matches!(
                    path.extension().and_then(|extension| extension.to_str()),
                    Some("tif" | "tiff")
                )
            })
            .collect()
    }

    /// Every `.tif` below `folder`.
    pub fn tiffs(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut pending = vec![folder.to_path_buf()];
        while let Some(current) = pending.pop() {
            for entry in std::fs::read_dir(current).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else if matches!(
                    path.extension().and_then(|extension| extension.to_str()),
                    Some("tif" | "tiff")
                ) {
                    found.push(path);
                }
            }
        }
        found
    }
}
