//! Frame classification of in-memory frames for the outlier tests.

use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::CancelToken;
use stacker_core::library::GroupId;
use stacker_core::outlier::GroupAnalysis;
use stacker_core::stack::pipeline::{GroupJob, GroupPipeline};
use stacker_core::stack::settings::StackSettings;
use std::path::PathBuf;
use std::sync::Arc;

/// Classifies in-memory frames the way the pipeline classifies a group.
pub struct ClassificationRun;

impl ClassificationRun {
    /// The frames as shared sources (copies that share the pixel data).
    pub fn shared(frames: &[MemorySource]) -> Vec<Arc<dyn FrameSource>> {
        frames
            .iter()
            .map(|frame| {
                Arc::new(MemorySource {
                    name: frame.name.clone(),
                    metadata: frame.metadata.clone(),
                    image: frame.image.clone(),
                }) as Arc<dyn FrameSource>
            })
            .collect()
    }

    /// Classifies `frames` as Group 1 with the default settings; stops on `cancel`.
    pub fn classify(
        frames: Vec<Arc<dyn FrameSource>>,
        cancel: &CancelToken,
    ) -> stacker_core::Result<GroupAnalysis> {
        let job = GroupJob {
            group: GroupId(1),
            name: "Group 1".into(),
            directory: PathBuf::new(),
            frames,
        };
        GroupPipeline::classify(&job, &StackSettings::default(), cancel)
    }

    /// The analysis of `frames`, which must not fail.
    pub fn analyze(frames: &[MemorySource]) -> GroupAnalysis {
        Self::classify(Self::shared(frames), &CancelToken::new()).unwrap()
    }
}
