//! The scratch folders the UI tests write their frames into.

use std::path::PathBuf;

/// The folders a UI test writes under the target temp directory. It wraps the one function of
/// the core fixtures that the UI tests use, so they never name `stacker_core_fixtures`.
pub struct TemporaryFolder;

impl TemporaryFolder {
    /// An empty directory called `name` under the target temp dir.
    pub fn create(name: &str) -> PathBuf {
        stacker_core_fixtures::TemporaryFolder::create(name)
    }
}
