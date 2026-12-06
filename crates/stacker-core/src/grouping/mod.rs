//! Automatic grouping of a listing into focus brackets (GRP-01).

pub mod descriptor;
pub mod rules;
pub mod verify;

use crate::image::Rgba8;
use crate::io::metadata::FrameMetadata;
use crate::library::ItemId;
use std::path::PathBuf;
use std::sync::Arc;

/// One decodable item as grouping sees it.
#[derive(Clone, Debug)]
pub struct GroupingItem {
    /// The id of the item in the library.
    pub id: ItemId,
    /// The file the item was read from.
    pub path: PathBuf,
    /// The metadata the rules compare.
    pub metadata: FrameMetadata,
    /// The thumbnail the descriptor is computed from.
    pub thumbnail: Arc<Rgba8>,
}

use self::descriptor::Descriptor;
use self::rules::Thresholds;
use self::verify::SiftVerifier;
use crate::Result;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::NaturalOrder;

/// One run of the grouping cascade over the items in capture order: the items, their
/// descriptors, the thresholds and the verifier the pairs are judged with.
pub struct AutomaticGrouping<'run> {
    order: Vec<&'run GroupingItem>,
    descriptors: Vec<Descriptor>,
    verifier: &'run SiftVerifier,
    thresholds: Thresholds,
    cancel: &'run CancelToken,
}

impl<'run> AutomaticGrouping<'run> {
    /// Partitions `items` into focus brackets, each in capture order. Frames that
    /// match nothing stay out (a group of one is not a group). Progress is one
    /// step per item.
    ///
    /// Per adjacent pair in capture order: hard cut on metadata, time-gap cut,
    /// then the descriptor ZNCC (confident same / different), then SIFT for the
    /// pairs in between. A frame that fails against its predecessor is compared
    /// with the frames i-2 and i-3 of the same group before it is cut.
    pub fn run(
        items: &'run [GroupingItem],
        verifier: &'run SiftVerifier,
        sink: &dyn EventSink<Progress>,
        cancel: &'run CancelToken,
    ) -> Result<Vec<Vec<ItemId>>> {
        let run = Self::prepare(items, verifier, cancel);
        let groups = run.cut_runs(sink)?;
        Ok(groups
            .into_iter()
            .filter(|group| group.len() > 1)
            .map(|group| group.into_iter().map(|index| run.order[index].id).collect())
            .collect())
    }

    /// The items in capture order (ties by natural file name) with their descriptors.
    fn prepare(
        items: &'run [GroupingItem],
        verifier: &'run SiftVerifier,
        cancel: &'run CancelToken,
    ) -> Self {
        let mut order: Vec<&GroupingItem> = items.iter().collect();
        order.sort_by(|first, second| {
            first
                .metadata
                .capture_time
                .cmp(&second.metadata.capture_time)
                .then_with(|| {
                    NaturalOrder::compare(
                        &first.path.file_name().unwrap_or_default().to_string_lossy(),
                        &second
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    )
                })
        });
        let descriptors: Vec<Descriptor> = order
            .iter()
            .map(|item| Descriptor::of(&item.thumbnail))
            .collect();
        Self {
            order,
            descriptors,
            verifier,
            thresholds: Thresholds::default(),
            cancel,
        }
    }

    /// Walks the items in order and cuts them into runs of indices into `order`, reporting one
    /// progress step per item.
    fn cut_runs(&self, sink: &dyn EventSink<Progress>) -> Result<Vec<Vec<usize>>> {
        let total = self.order.len();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut current: Vec<usize> = Vec::new();
        let mut gaps: Vec<i64> = Vec::new();
        for index in 0..total {
            self.cancel.check()?;
            if let Some(&previous) = current.last() {
                let gap = self.order[index].metadata.capture_time
                    - self.order[previous].metadata.capture_time;
                let cut = self
                    .thresholds
                    .hard_cut(&self.order[previous].metadata, &self.order[index].metadata)
                    .is_some()
                    || self.thresholds.time_gap_cut(gap, &gaps).is_some();
                if !cut && self.joins(&current, index)? {
                    gaps.push(gap);
                    current.push(index);
                } else {
                    groups.push(std::mem::take(&mut current));
                    gaps.clear();
                    current.push(index);
                }
            } else {
                current.push(index);
            }
            sink.send(Progress::new(index + 1, total));
        }
        groups.push(current);
        Ok(groups)
    }

    /// Whether frame `index` continues the group `current`: it must match the last
    /// member or, failing that, one of the `look_back` members before it.
    fn joins(&self, current: &[usize], index: usize) -> Result<bool> {
        let thresholds = &self.thresholds;
        for (distance, &earlier) in current.iter().rev().take(thresholds.look_back).enumerate() {
            if distance > 0
                && thresholds
                    .hard_cut(&self.order[earlier].metadata, &self.order[index].metadata)
                    .is_some()
            {
                continue;
            }
            self.cancel.check()?;
            let correlation = self.descriptors[earlier].correlation(&self.descriptors[index]);
            let same = if correlation >= thresholds.zncc_same {
                true
            } else if correlation <= thresholds.zncc_different {
                false
            } else {
                self.verifier
                    .same_scene(self.order[earlier], self.order[index])?
                    .same_scene
            };
            if same {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
