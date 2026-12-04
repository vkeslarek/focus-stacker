//! Automatic grouping of a listing into focus brackets (GRP-01).

pub mod descriptor;
pub mod rules;
pub mod verify;

use crate::image::Rgba8;
use crate::io::meta::FrameMeta;
use crate::library::ItemId;
use std::path::PathBuf;
use std::sync::Arc;

/// One decodable item as grouping sees it.
#[derive(Clone, Debug)]
pub struct GroupingItem {
    pub id: ItemId,
    pub path: PathBuf,
    pub meta: FrameMeta,
    /// The thumbnail the descriptor is computed from.
    pub thumb: Arc<Rgba8>,
}

use self::descriptor::{Descriptor, descriptor, zncc};
use self::rules::{Thresholds, hard_cut, time_gap_cut};
use self::verify::PairVerifier;
use crate::Result;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::natural_cmp;

/// Partitions `items` into focus brackets, each in capture order. Frames that
/// match nothing stay out (a group of one is not a group). Progress is one
/// step per item.
///
/// Per adjacent pair in capture order: hard cut on metadata, time-gap cut,
/// then the descriptor ZNCC (confident same / different), then SIFT for the
/// pairs in between. A frame that fails against its predecessor is compared
/// with the frames i-2 and i-3 of the same group before it is cut.
pub fn group_automatically(
    items: &[GroupingItem],
    verifier: &dyn PairVerifier,
    sink: &dyn EventSink<Progress>,
    cancel: &CancelToken,
) -> Result<Vec<Vec<ItemId>>> {
    let t = Thresholds::default();
    let mut order: Vec<&GroupingItem> = items.iter().collect();
    order.sort_by(|a, b| {
        a.meta.capture_time.cmp(&b.meta.capture_time).then_with(|| {
            natural_cmp(
                &a.path.file_name().unwrap_or_default().to_string_lossy(),
                &b.path.file_name().unwrap_or_default().to_string_lossy(),
            )
        })
    });
    let descriptors: Vec<Descriptor> = order.iter().map(|i| descriptor(&i.thumb)).collect();

    let total = order.len();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut gaps: Vec<i64> = Vec::new();
    for i in 0..total {
        cancel.check()?;
        if let Some(&prev) = current.last() {
            let gap = order[i].meta.capture_time - order[prev].meta.capture_time;
            let cut = hard_cut(&order[prev].meta, &order[i].meta).is_some()
                || time_gap_cut(gap, &gaps, &t).is_some();
            if !cut && joins(&order, &descriptors, &current, i, verifier, &t, cancel)? {
                gaps.push(gap);
                current.push(i);
            } else {
                groups.push(std::mem::take(&mut current));
                gaps.clear();
                current.push(i);
            }
        } else {
            current.push(i);
        }
        sink.send(Progress::new(i + 1, total));
    }
    groups.push(current);
    Ok(groups
        .into_iter()
        .filter(|g| g.len() > 1)
        .map(|g| g.into_iter().map(|i| order[i].id).collect())
        .collect())
}

/// Whether frame `i` continues the group `current`: it must match the last
/// member or, failing that, one of the `look_back` members before it.
fn joins(
    order: &[&GroupingItem],
    descriptors: &[Descriptor],
    current: &[usize],
    i: usize,
    verifier: &dyn PairVerifier,
    t: &Thresholds,
    cancel: &CancelToken,
) -> Result<bool> {
    for (k, &j) in current.iter().rev().take(t.look_back).enumerate() {
        if k > 0 && hard_cut(&order[j].meta, &order[i].meta).is_some() {
            continue;
        }
        cancel.check()?;
        let z = zncc(&descriptors[j], &descriptors[i]);
        let same = if z >= t.zncc_same {
            true
        } else if z <= t.zncc_different {
            false
        } else {
            verifier.same_scene(order[j], order[i])?.same_scene
        };
        if same {
            return Ok(true);
        }
    }
    Ok(false)
}
