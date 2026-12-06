//! JPEG, TIFF and PNG into the working encoding (A5): sRGB-primaries
//! colour, BT.709 curve, 16-bit.

use crate::ffi::vips::{OperationArgument, VipsImage, VipsOperation};
use crate::image::Rgb16;
use crate::{Error, Result};
use std::path::Path;

/// The `VipsBandFormat` value of 8-bit samples.
const FORMAT_UNSIGNED_BYTE: i32 = 0;
/// The `VipsBandFormat` value of 16-bit samples.
const FORMAT_UNSIGNED_SHORT: i32 = 2;

/// The tone curve of the working encoding: sRGB-encoded codes to BT.709-encoded 16-bit codes.
struct ToneCurve;

impl ToneCurve {
    /// The sRGB transfer curve inverted: an encoded value in 0..=1 to linear light.
    fn srgb_to_linear(encoded: f64) -> f64 {
        if encoded <= 0.04045 {
            encoded / 12.92
        } else {
            ((encoded + 0.055) / 1.055).powf(2.4)
        }
    }

    /// The BT.709 transfer curve: linear light to an encoded value in 0..=1.
    fn bt709_encode(linear: f64) -> f64 {
        if linear < 0.018 {
            4.5 * linear
        } else {
            1.099 * linear.powf(0.45) - 0.099
        }
    }

    /// Table from an sRGB-encoded code (`0..=max`) to a BT.709-encoded 16-bit code.
    fn table(maximum: usize) -> Vec<u16> {
        (0..=maximum)
            .map(|code| {
                let linear = Self::srgb_to_linear(code as f64 / maximum as f64);
                (Self::bt709_encode(linear) * 65535.0)
                    .round()
                    .clamp(0.0, 65535.0) as u16
            })
            .collect()
    }
}

/// Decodes raster files (JPEG, TIFF, PNG) into the working encoding.
pub struct RasterDecoder;

impl RasterDecoder {
    /// The libvips loader for the extension of `path`.
    fn loader_for(path: &Path) -> Result<&'static str> {
        match path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("jpg" | "jpeg") => Ok("jpegload"),
            Some("png") => Ok("pngload"),
            Some("tif" | "tiff") => Ok("tiffload"),
            _ => Err(Error::Invalid(format!(
                "not a raster file: {}",
                path.display()
            ))),
        }
    }

    /// Decode a raster file to the working encoding. An embedded ICC profile is
    /// transformed to sRGB, alpha is dropped and grey becomes R = G = B.
    pub fn decode(path: &Path) -> Result<Rgb16> {
        let file = path
            .to_str()
            .ok_or_else(|| Error::Invalid(format!("path is not UTF-8: {}", path.display())))?;
        let mut image = VipsOperation::call(
            Self::loader_for(path)?,
            &[("filename", OperationArgument::Text(file))],
        )?
        .image("out")?;
        image = VipsOperation::call("autorot", &[("in", OperationArgument::Image(&image))])?
            .image("out")?;
        if image.bands() >= 3 && image.field_as_string("icc-profile-data").is_some() {
            image = VipsOperation::call(
                "icc_transform",
                &[
                    ("in", OperationArgument::Image(&image)),
                    ("output_profile", OperationArgument::Text("srgb")),
                    ("embedded", OperationArgument::Bool(true)),
                ],
            )?
            .image("out")?;
        }
        if image.format() != FORMAT_UNSIGNED_BYTE && image.format() != FORMAT_UNSIGNED_SHORT {
            image = VipsOperation::call(
                "cast",
                &[
                    ("in", OperationArgument::Image(&image)),
                    ("format", OperationArgument::Enum("ushort")),
                ],
            )?
            .image("out")?;
        }
        Self::to_working_encoding(&image)
    }

    /// The pixels of `image` in the working encoding: BT.709 curve, three colour channels.
    fn to_working_encoding(image: &VipsImage) -> Result<Rgb16> {
        let (width, height, bands) = (
            image.width() as usize,
            image.height() as usize,
            image.bands() as usize,
        );
        // Colour bands: grey (1, 2 with alpha) or RGB (3, 4 with alpha).
        let colour_bands = match bands {
            1 | 2 => 1,
            3 | 4 => 3,
            count => {
                return Err(Error::Invalid(format!(
                    "unsupported band count {n}",
                    n = count
                )));
            }
        };
        let bytes = image.to_bytes()?;
        let wide = image.format() == FORMAT_UNSIGNED_SHORT;
        let table = ToneCurve::table(if wide { 65535 } else { 255 });
        let sample = |index: usize| -> u16 {
            if wide {
                table[u16::from_ne_bytes([bytes[2 * index], bytes[2 * index + 1]]) as usize]
            } else {
                table[bytes[index] as usize]
            }
        };
        let mut data = Vec::with_capacity(width * height * 3);
        for pixel in 0..width * height {
            let base = pixel * bands;
            if colour_bands == 1 {
                let grey = sample(base);
                data.extend_from_slice(&[grey, grey, grey]);
            } else {
                data.extend_from_slice(&[sample(base), sample(base + 1), sample(base + 2)]);
            }
        }
        Rgb16::new(width as u32, height as u32, data)
    }
}
