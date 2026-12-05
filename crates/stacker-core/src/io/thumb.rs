//! Thumbnails for any listed file without a full RAW decode.

use crate::ffi::vips::{Arg, VipsImage, VipsOperation};
use crate::image::Rgba8;
use crate::io::meta::FileKind;
use crate::io::raw;
use crate::{Error, Result};
use std::path::Path;

// VipsBandFormat value.
const FORMAT_USHORT: i32 = 2;

/// Loads thumbnails of listed files.
pub struct ThumbnailLoader;

impl ThumbnailLoader {
    /// A thumbnail whose longest side is at most `max_px` (images already
    /// smaller are not enlarged), rotated upright. RAW files use the embedded
    /// JPEG preview. Errors carry the decoder's own message.
    pub fn load(path: &Path, max_px: u32) -> Result<Rgba8> {
        let size = Arg::Int(max_px.max(1) as i32);
        let height = Arg::Int(max_px.max(1) as i32);
        let img = match FileKind::of(path) {
            Some(FileKind::Raw) => {
                let preview = raw::RawDecoder::embedded_preview(path)?;
                VipsOperation::call(
                    "thumbnail_buffer",
                    &[
                        ("buffer", Arg::Blob(&preview)),
                        ("width", size),
                        ("height", height),
                        ("size", Arg::Enum("down")),
                    ],
                )?
                .image("out")?
            }
            Some(FileKind::Raster) => {
                let file = path.to_str().ok_or_else(|| {
                    Error::Invalid(format!("path is not UTF-8: {}", path.display()))
                })?;
                VipsOperation::call(
                    "thumbnail",
                    &[
                        ("filename", Arg::Str(file)),
                        ("width", size),
                        ("height", height),
                        ("size", Arg::Enum("down")),
                    ],
                )?
                .image("out")?
            }
            None => {
                return Err(Error::Invalid(format!(
                    "unsupported file type: {}",
                    path.display()
                )));
            }
        };
        Self::to_rgba8(&img)
    }

    /// The 8-bit RGBA pixels of `img`, grey and alpha bands expanded.
    fn to_rgba8(img: &VipsImage) -> Result<Rgba8> {
        let (w, h, bands) = (
            img.width() as usize,
            img.height() as usize,
            img.bands() as usize,
        );
        if !(1..=4).contains(&bands) {
            return Err(Error::Invalid(format!("unsupported band count {bands}")));
        }
        let bytes = img.to_bytes()?;
        let wide = img.format() == FORMAT_USHORT;
        let sample = |i: usize| -> u8 {
            if wide {
                let v = u16::from_ne_bytes([bytes[2 * i], bytes[2 * i + 1]]) as u32;
                ((v + 128) / 257) as u8
            } else {
                bytes[i]
            }
        };
        let mut data = Vec::with_capacity(w * h * 4);
        for px in 0..w * h {
            let b = px * bands;
            let (rgb, alpha) = match bands {
                1 => ([sample(b); 3], 255),
                2 => ([sample(b); 3], sample(b + 1)),
                3 => ([sample(b), sample(b + 1), sample(b + 2)], 255),
                _ => ([sample(b), sample(b + 1), sample(b + 2)], sample(b + 3)),
            };
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
        }
        Rgba8::new(w as u32, h as u32, data)
    }
}
