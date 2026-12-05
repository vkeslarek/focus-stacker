//! Automatic grouping of items for the grouping tests.

use stacker_core::grouping::GroupingItem;
use stacker_core::grouping::group_automatically;
use stacker_core::grouping::verify::SiftVerifier;
use stacker_core::jobs::{CancelToken, Progress};

/// Runs the automatic grouping.
pub struct GroupingRun;

impl GroupingRun {
    /// The groups `group_automatically` finds in `items`, as lists of item ids.
    pub fn automatic(items: &[GroupingItem]) -> Vec<Vec<u32>> {
        let verifier = SiftVerifier::new();
        let groups =
            group_automatically(items, &verifier, &|_: Progress| {}, &CancelToken::new()).unwrap();
        groups
            .into_iter()
            .map(|group| group.into_iter().map(|id| id.0).collect())
            .collect()
    }
}
