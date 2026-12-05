//! Folders and files that tests write under the target temp directory.

use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::testkit::files;
use stacker_core::testkit::synth::SynthStack;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The folders and files a test writes under the target temp directory.
pub struct TemporaryFolder;

impl TemporaryFolder {
    /// The folder under the build's target directory that cargo reserves for test files
    /// (`target/tmp`), found from the path of the running test binary: the folder that holds
    /// cargo's `.fingerprint` folder is the profile folder, and its parent is the target
    /// directory. The system temp folder when the binary is not in a cargo target directory.
    fn root() -> PathBuf {
        let target = std::env::current_exe().ok().and_then(|binary| {
            binary
                .ancestors()
                .find(|folder| folder.join(".fingerprint").is_dir())
                .and_then(Path::parent)
                .map(PathBuf::from)
        });
        target.map_or_else(std::env::temp_dir, |target| target.join("tmp"))
    }

    /// An empty directory called `name` under the target temp dir.
    pub fn create(name: &str) -> PathBuf {
        let dir = Self::root().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Writes the frames of `stack` as `<prefix>NN.tif` into `dir`, one second
    /// apart from `base_time` on; returns the paths in frame order.
    pub fn write_group_files(
        stack: &SynthStack,
        dir: &Path,
        prefix: &str,
        base_time: i64,
    ) -> Vec<PathBuf> {
        stack
            .frames
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let path = dir.join(format!("{prefix}{k:02}.tif"));
                files::write_tiff(&path, &f.image, true, None).unwrap();
                files::set_mtime(&path, base_time + k as i64).unwrap();
                path
            })
            .collect()
    }

    /// The files at `paths` as frame sources.
    pub fn file_sources(paths: &[PathBuf]) -> Vec<Arc<dyn FrameSource>> {
        paths
            .iter()
            .map(|p| Arc::new(FileSource::new(p)) as Arc<dyn FrameSource>)
            .collect()
    }

    /// Every file name under `dir/stacked` ending in `.tif` or `.partial`.
    pub fn stacked_outputs(dir: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir.join("stacked")) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tif") || n.ends_with(".partial"))
            .collect();
        names.sort();
        names
    }
}
