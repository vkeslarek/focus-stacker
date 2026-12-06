//! Folders and files that tests write under the target temp directory.

use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::testkit::files::TestFiles;
use stacker_core::testkit::synthetic::SyntheticStack;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folders and files a test writes under the target temp directory.
pub struct TemporaryFolder;

impl TemporaryFolder {
    /// The folder under the build's target directory that cargo reserves for test files
    /// (`target/tmp`). The target directory is the nearest ancestor of the running test binary
    /// that holds cargo's `CACHEDIR.TAG`.
    ///
    /// # Panics
    ///
    /// When the binary is not inside a cargo target directory. Test files never go to the
    /// system temp folder.
    fn root() -> PathBuf {
        let binary = std::env::current_exe().expect("the path of the running test binary");
        let target = binary
            .ancestors()
            .find(|folder| folder.join("CACHEDIR.TAG").is_file())
            .unwrap_or_else(|| {
                panic!(
                    "no CACHEDIR.TAG above {}: tests must run from a cargo target directory",
                    binary.display()
                )
            });
        target.join("tmp")
    }

    /// An empty directory called `name` under the target temp dir.
    pub fn create(name: &str) -> PathBuf {
        let directory = Self::root().join(name);
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    /// Writes the frames of `stack` as `<prefix>NN.tif` into `directory`, one second
    /// apart from `base_time` on; returns the paths in frame order.
    pub fn write_group_files(
        stack: &SyntheticStack,
        directory: &Path,
        prefix: &str,
        base_time: i64,
    ) -> Vec<PathBuf> {
        stack
            .frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                let path = directory.join(format!("{prefix}{k:02}.tif", k = index));
                TestFiles::write_tiff(&path, &frame.image, true, None).unwrap();
                TestFiles::set_modified_time(&path, base_time + index as i64).unwrap();
                path
            })
            .collect()
    }

    /// The files at `paths` as frame sources.
    pub fn file_sources(paths: &[PathBuf]) -> Vec<Arc<dyn FrameSource>> {
        paths
            .iter()
            .map(|path| Arc::new(FileSource::new(path)) as Arc<dyn FrameSource>)
            .collect()
    }

    /// Every file name under `dir/stacked` ending in `.tif` or `.partial`.
    pub fn stacked_outputs(directory: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(directory.join("stacked")) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".tif") || name.ends_with(".partial"))
            .collect();
        names.sort();
        names
    }
}
