//! Core thumbnails (RGBA, straight alpha) as gpui render images (BGRA).

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use stacker_core::image::Rgba8;
use stacker_core::library::ItemId;
use std::collections::HashMap;
use std::sync::Arc;

/// gpui draws `RenderImage` in BGRA order, so red and blue swap places.
pub fn to_render_image(t: &Rgba8) -> Arc<RenderImage> {
    let mut data = t.data.clone();
    for px in data.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buf = RgbaImage::from_raw(t.width, t.height, data)
        .expect("Rgba8 guarantees width * height * 4 bytes");
    Arc::new(RenderImage::new(vec![Frame::new(buf)]))
}

/// One converted image per item, so a tile redrawn on every frame does not
/// convert (and upload) its thumbnail again.
#[derive(Default)]
pub struct ThumbCache {
    images: HashMap<ItemId, Arc<RenderImage>>,
}

impl ThumbCache {
    pub fn get_or_convert(&mut self, id: ItemId, thumb: &Rgba8) -> Arc<RenderImage> {
        self.images
            .entry(id)
            .or_insert_with(|| to_render_image(thumb))
            .clone()
    }

    /// Forgets every image, for a new directory.
    pub fn clear(&mut self) {
        self.images.clear();
    }
}
