use stacker_core::api::{ItemId, Thumbnail};
use stacker_ui::thumbnails::{ThumbCache, thumbnail_to_render_image};
use std::sync::Arc;

/// 3 x 2 pixels, every channel distinct so a wrong swap shows.
fn source() -> Thumbnail {
    let data: Vec<u8> = (0..6u8)
        .flat_map(|p| [p * 10 + 1, p * 10 + 2, p * 10 + 3, 200 + p])
        .collect();
    Thumbnail {
        width: 3,
        height: 2,
        rgba: Arc::from(data.as_slice()),
    }
}

#[test]
fn thumbnails_convert_to_bgra() {
    let src = source();
    let img = thumbnail_to_render_image(&src);
    let expected: Vec<u8> = src
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect();
    assert_eq!(img.as_bytes(0).unwrap(), expected.as_slice());
    let size = img.size(0);
    assert_eq!((size.width.0, size.height.0), (3, 2));
    assert_eq!(img.frame_count(), 1);
}

#[test]
fn cache_converts_each_item_once() {
    let mut cache = ThumbCache::default();
    let a = cache.get_or_load(ItemId(0), || Some(source())).unwrap();
    let again = cache
        .get_or_load(ItemId(0), || panic!("a cached item is not loaded again"))
        .unwrap();
    assert!(Arc::ptr_eq(&a, &again));
    let b = cache.get_or_load(ItemId(1), || Some(source())).unwrap();
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(cache.get_or_load(ItemId(2), || None).is_none());
}
