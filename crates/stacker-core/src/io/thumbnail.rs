//! Thumbnails for any listed file without a full RAW decode.

use crate::ffi::vips::{OperationArgument, VipsImage, VipsOperation};
use crate::image::Rgba8;
use crate::io::metadata::FileKind;
use crate::io::raw;
use crate::{Error, Result};
use std::path::Path;

/// The `VipsBandFormat` value of 16-bit samples.
const FORMAT_UNSIGNED_SHORT: i32 = 2;

/// Loads thumbnails of listed files.
pub struct ThumbnailLoader;

impl ThumbnailLoader {
    /// A thumbnail whose longest side is at most `maximum_pixels` (images already
    /// smaller are not enlarged), rotated upright. RAW files use the embedded
    /// JPEG preview. Errors carry the decoder's own message.
    pub fn load(path: &Path, maximum_pixels: u32) -> Result<Rgba8> {
        let size = OperationArgument::Integer(maximum_pixels.max(1) as i32);
        let height = OperationArgument::Integer(maximum_pixels.max(1) as i32);
        let image = match FileKind::of(path) {
            Some(FileKind::Raw) => {
                let preview = raw::RawDecoder::embedded_preview(path)?;
                VipsOperation::call(
                    "thumbnail_buffer",
                    &[
                        ("buffer", OperationArgument::Blob(&preview)),
                        ("width", size),
                        ("height", height),
                        ("size", OperationArgument::Enum("down")),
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
                        ("filename", OperationArgument::Text(file)),
                        ("width", size),
                        ("height", height),
                        ("size", OperationArgument::Enum("down")),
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
        Self::to_rgba8(&image)
    }

    /// The 8-bit RGBA pixels of `image`, grey and alpha bands expanded.
    fn to_rgba8(image: &VipsImage) -> Result<Rgba8> {
        let (width, height, bands) = (
            image.width() as usize,
            image.height() as usize,
            image.bands() as usize,
        );
        if !(1..=4).contains(&bands) {
            return Err(Error::Invalid(format!("unsupported band count {bands}")));
        }
        let bytes = image.to_bytes()?;
        let wide = image.format() == FORMAT_UNSIGNED_SHORT;
        let sample = |index: usize| -> u8 {
            if wide {
                let value = u16::from_ne_bytes([bytes[2 * index], bytes[2 * index + 1]]) as u32;
                ((value + 128) / 257) as u8
            } else {
                bytes[index]
            }
        };
        let mut data = Vec::with_capacity(width * height * 4);
        for pixel in 0..width * height {
            let first_band = pixel * bands;
            let (rgb, alpha) = match bands {
                1 => ([sample(first_band); 3], 255),
                2 => ([sample(first_band); 3], sample(first_band + 1)),
                3 => (
                    [
                        sample(first_band),
                        sample(first_band + 1),
                        sample(first_band + 2),
                    ],
                    255,
                ),
                _ => (
                    [
                        sample(first_band),
                        sample(first_band + 1),
                        sample(first_band + 2),
                    ],
                    sample(first_band + 3),
                ),
            };
            data.extend_from_slice(&[rgb[0], rgb[1], rgb[2], alpha]);
        }
        Rgba8::new(width as u32, height as u32, data)
    }
}
