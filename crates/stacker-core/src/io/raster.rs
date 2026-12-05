//! JPEG, TIFF and PNG into the working encoding (A5): sRGB-primaries
//! colour, BT.709 curve, 16-bit.

use crate::ffi::vips::{Arg, VipsImage, VipsOperation};
use crate::image::Rgb16;
use crate::{Error, Result};
use std::path::Path;

// VipsBandFormat values.
const FORMAT_UCHAR: i32 = 0;
const FORMAT_USHORT: i32 = 2;

/// The tone curve of the working encoding: sRGB-encoded codes to BT.709-encoded 16-bit codes.
struct ToneCurve;

impl ToneCurve {
    /// The sRGB transfer curve inverted: an encoded value in 0..=1 to linear light.
    fn srgb_to_linear(v: f64) -> f64 {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }

    /// The BT.709 transfer curve: linear light to an encoded value in 0..=1.
    fn bt709_encode(l: f64) -> f64 {
        if l < 0.018 {
            4.5 * l
        } else {
            1.099 * l.powf(0.45) - 0.099
        }
    }

    /// Table from an sRGB-encoded code (`0..=max`) to a BT.709-encoded 16-bit code.
    fn table(max: usize) -> Vec<u16> {
        (0..=max)
            .map(|c| {
                let l = Self::srgb_to_linear(c as f64 / max as f64);
                (Self::bt709_encode(l) * 65535.0)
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
            .and_then(|e| e.to_str())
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
        let mut img =
            VipsOperation::call(Self::loader_for(path)?, &[("filename", Arg::Str(file))])?
                .image("out")?;
        img = VipsOperation::call("autorot", &[("in", Arg::Image(&img))])?.image("out")?;
        if img.bands() >= 3 && img.field_as_string("icc-profile-data").is_some() {
            img = VipsOperation::call(
                "icc_transform",
                &[
                    ("in", Arg::Image(&img)),
                    ("output_profile", Arg::Str("srgb")),
                    ("embedded", Arg::Bool(true)),
                ],
            )?
            .image("out")?;
        }
        if img.format() != FORMAT_UCHAR && img.format() != FORMAT_USHORT {
            img = VipsOperation::call(
                "cast",
                &[("in", Arg::Image(&img)), ("format", Arg::Enum("ushort"))],
            )?
            .image("out")?;
        }
        Self::to_working_encoding(&img)
    }

    /// The pixels of `img` in the working encoding: BT.709 curve, three colour channels.
    fn to_working_encoding(img: &VipsImage) -> Result<Rgb16> {
        let (w, h, bands) = (
            img.width() as usize,
            img.height() as usize,
            img.bands() as usize,
        );
        // Colour bands: grey (1, 2 with alpha) or RGB (3, 4 with alpha).
        let colour_bands = match bands {
            1 | 2 => 1,
            3 | 4 => 3,
            n => return Err(Error::Invalid(format!("unsupported band count {n}"))),
        };
        let bytes = img.to_bytes()?;
        let wide = img.format() == FORMAT_USHORT;
        let table = ToneCurve::table(if wide { 65535 } else { 255 });
        let sample = |i: usize| -> u16 {
            if wide {
                table[u16::from_ne_bytes([bytes[2 * i], bytes[2 * i + 1]]) as usize]
            } else {
                table[bytes[i] as usize]
            }
        };
        let mut data = Vec::with_capacity(w * h * 3);
        for px in 0..w * h {
            let base = px * bands;
            if colour_bands == 1 {
                let v = sample(base);
                data.extend_from_slice(&[v, v, v]);
            } else {
                data.extend_from_slice(&[sample(base), sample(base + 1), sample(base + 2)]);
            }
        }
        Rgb16::new(w as u32, h as u32, data)
    }
}
