//! Group jobs for the pipeline and batch tests.

use stacker_core::io::source::FrameSource;
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::GroupJob;
use stacker_core::testkit::synthetic::SyntheticStack;
use std::path::Path;
use std::sync::Arc;

use crate::TemporaryFolder;

/// Builds the `GroupJob`s the tests feed to the pipeline and the batch.
pub struct GroupJobBuilder;

impl GroupJobBuilder {
    /// Group `id`, named `Group <id>`: the frames of `stack` written into `folder` as
    /// `<prefix>NN.tif`, with capture times that depend on `id`.
    pub fn for_stack(id: u32, folder: &Path, prefix: &str, stack: &SyntheticStack) -> GroupJob {
        let paths =
            TemporaryFolder::write_group_files(stack, folder, prefix, 1_000 + 100 * id as i64);
        GroupJob {
            group: GroupId(id),
            name: format!("Group {id}"),
            directory: folder.to_path_buf(),
            frames: TemporaryFolder::file_sources(&paths),
        }
    }

    /// Group 1 with the given `frames` and `folder` as its output folder.
    pub fn for_frames(folder: &Path, frames: Vec<Arc<dyn FrameSource>>) -> GroupJob {
        GroupJob {
            group: GroupId(1),
            name: "Group 1".into(),
            directory: folder.to_path_buf(),
            frames,
        }
    }
}
