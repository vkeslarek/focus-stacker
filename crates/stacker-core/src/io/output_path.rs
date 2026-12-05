//! Where the stacked TIFF of a group goes (A4, A10).

use std::path::{Path, PathBuf};

/// Where the stacked TIFF of a group goes.
pub struct OutputPath;

impl OutputPath {
    /// `<dir>/stacked/<stem>_stack.tif`; while that name exists, `_stack-2.tif`,
    /// `_stack-3.tif`, and so on. Neither creates the directory nor canonicalises
    /// `dir`.
    pub fn next_free(dir: &Path, first_file: &Path) -> PathBuf {
        let stem = first_file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "stack".to_owned());
        let out_dir = dir.join("stacked");
        let first = out_dir.join(format!("{stem}_stack.tif"));
        if !first.exists() {
            return first;
        }
        (2u32..)
            .map(|n| out_dir.join(format!("{stem}_stack-{n}.tif")))
            .find(|p| !p.exists())
            .expect("an unused numeric suffix exists")
    }
}
