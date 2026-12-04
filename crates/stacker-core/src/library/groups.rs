//! Groups of items.

use super::{GroupId, ItemId};

#[derive(Clone, Debug)]
pub struct Group {
    pub id: GroupId,
    /// `Group N`.
    pub name: String,
    /// Always sorted by capture time.
    pub members: Vec<ItemId>,
    pub selected: bool,
    /// Queued or processing in a batch.
    pub locked: bool,
}
