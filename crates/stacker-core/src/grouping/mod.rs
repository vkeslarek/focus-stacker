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
