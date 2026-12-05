//! Core thumbnails (RGBA, straight alpha) as gpui render images (BGRA).

use gpui_kit::RenderImage;
use image::{Frame, RgbaImage};
use stacker_core::api::Thumbnail;
use stacker_core::image::Rgba8;
use stacker_core::library::ItemId;
use std::collections::HashMap;
use std::sync::Arc;

/// gpui draws `RenderImage` in BGRA order, so red and blue swap places.
pub fn to_render_image(t: &Rgba8) -> Arc<RenderImage> {
    bgra_image(t.width, t.height, t.data.clone())
}

/// The same conversion for the facade's `Thumbnail` (RGBA bytes).
pub fn thumbnail_to_render_image(t: &Thumbnail) -> Arc<RenderImage> {
    bgra_image(t.width, t.height, t.rgba.to_vec())
}

fn bgra_image(width: u32, height: u32, mut data: Vec<u8>) -> Arc<RenderImage> {
    for px in data.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buf = RgbaImage::from_raw(width, height, data)
        .expect("a thumbnail holds width * height * 4 bytes");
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

    /// The cached image of `id`, else the converted thumbnail `load` yields.
    pub fn get_or_load(
        &mut self,
        id: ItemId,
        load: impl FnOnce() -> Option<Thumbnail>,
    ) -> Option<Arc<RenderImage>> {
        if let Some(image) = self.images.get(&id) {
            return Some(image.clone());
        }
        let image = thumbnail_to_render_image(&load()?);
        self.images.insert(id, image.clone());
        Some(image)
    }

    /// Forgets every image, for a new directory.
    pub fn clear(&mut self) {
        self.images.clear();
    }
}
