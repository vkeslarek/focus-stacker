//! Where the stacked TIFF of a group goes (A4, A10).

use std::path::{Path, PathBuf};

/// Where the stacked TIFF of a group goes.
pub struct OutputPath;

impl OutputPath {
    /// `<dir>/stacked/<stem>_stack.tif`; while that name exists, `_stack-2.tif`,
    /// `_stack-3.tif`, and so on. Neither creates the directory nor canonicalises
    /// `directory`.
    pub fn next_free(directory: &Path, first_file: &Path) -> PathBuf {
        let stem = first_file
            .file_stem()
            .map(|text| text.to_string_lossy().into_owned())
            .unwrap_or_else(|| "stack".to_owned());
        let output_directory = directory.join("stacked");
        let first = output_directory.join(format!("{stem}_stack.tif"));
        if !first.exists() {
            return first;
        }
        (2u32..)
            .map(|number| output_directory.join(format!("{stem}_stack-{n}.tif", n = number)))
            .find(|candidate| !candidate.exists())
            .expect("an unused numeric suffix exists")
    }
}
