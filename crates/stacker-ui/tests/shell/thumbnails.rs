//! The thumbnail cache and the conversion of a core thumbnail into a render image.

use stacker_core::api::{ItemId, Thumbnail};
use stacker_ui::thumbnails::{ThumbCache, thumbnail_to_render_image};
use std::sync::Arc;

/// The thumbnail the conversion tests start from.
struct SampleThumbnail;

impl SampleThumbnail {
    /// 3 x 2 pixels, every channel distinct so a wrong swap shows.
    fn three_by_two() -> Thumbnail {
        let data: Vec<u8> = (0..6u8)
            .flat_map(|value| [value * 10 + 1, value * 10 + 2, value * 10 + 3, 200 + value])
            .collect();
        Thumbnail {
            width: 3,
            height: 2,
            rgba: Arc::from(data.as_slice()),
        }
    }
}

/// A thumbnail converts to a render image with the channels swapped to BGRA.
#[test]
fn thumbnails_convert_to_bgra() {
    let thumbnail = SampleThumbnail::three_by_two();
    let image = thumbnail_to_render_image(&thumbnail);
    let expected: Vec<u8> = thumbnail
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
        .collect();
    assert_eq!(image.as_bytes(0).unwrap(), expected.as_slice());
    let size = image.size(0);
    assert_eq!((size.width.0, size.height.0), (3, 2));
    assert_eq!(image.frame_count(), 1);
}

/// The thumbnail cache converts each item once and returns the cached image afterwards.
#[test]
fn cache_converts_each_item_once() {
    let mut cache = ThumbCache::default();
    let first_entry = cache
        .get_or_load(ItemId(0), || Some(SampleThumbnail::three_by_two()))
        .unwrap();
    let again = cache
        .get_or_load(ItemId(0), || panic!("a cached item is not loaded again"))
        .unwrap();
    assert!(Arc::ptr_eq(&first_entry, &again));
    let second_entry = cache
        .get_or_load(ItemId(1), || Some(SampleThumbnail::three_by_two()))
        .unwrap();
    assert!(!Arc::ptr_eq(&first_entry, &second_entry));
    assert!(cache.get_or_load(ItemId(2), || None).is_none());
}
