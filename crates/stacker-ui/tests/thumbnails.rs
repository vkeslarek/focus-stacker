use stacker_core::api::Thumbnail;
use stacker_core::image::Rgba8;
use stacker_core::library::ItemId;
use stacker_ui::thumbnails::{ThumbCache, thumbnail_to_render_image, to_render_image};
use std::sync::Arc;

fn source() -> Rgba8 {
    // 3 x 2 pixels, every channel distinct so a wrong swap shows.
    let data: Vec<u8> = (0..6u8)
        .flat_map(|p| [p * 10 + 1, p * 10 + 2, p * 10 + 3, 200 + p])
        .collect();
    Rgba8::new(3, 2, data).unwrap()
}

#[test]
fn thumbnails_convert_to_bgra() {
    let src = source();
    let img = to_render_image(&src);
    let expected: Vec<u8> = src
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect();
    assert_eq!(img.as_bytes(0).unwrap(), expected.as_slice());
    let size = img.size(0);
    assert_eq!((size.width.0, size.height.0), (3, 2));
    assert_eq!(img.frame_count(), 1);

    // The facade's thumbnail converts the same way.
    let thumb = Thumbnail {
        width: src.width,
        height: src.height,
        rgba: Arc::from(src.data.as_slice()),
    };
    let from_facade = thumbnail_to_render_image(&thumb);
    assert_eq!(from_facade.as_bytes(0).unwrap(), expected.as_slice());
}

#[test]
fn cache_converts_each_item_once() {
    let src = source();
    let mut cache = ThumbCache::default();
    let a = cache.get_or_convert(ItemId(0), &src);
    assert!(Arc::ptr_eq(&a, &cache.get_or_convert(ItemId(0), &src)));
    assert!(!Arc::ptr_eq(&a, &cache.get_or_convert(ItemId(1), &src)));
}
