//! The only pixel containers in core.
//!
//! `Rgb16` holds the working encoding: BT.709-encoded values with sRGB
//! primaries, interleaved RGB.

mod filter;
mod opencv_mat;

pub use opencv_mat::OpenCv;

use crate::{Error, Result};

/// The width and height of an image, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Pixels per row.
    pub width: u32,
    /// Number of rows.
    pub height: u32,
}

/// A rectangle of pixels inside an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rectangle {
    /// Column of the left edge.
    pub x: u32,
    /// Row of the top edge.
    pub y: u32,
    /// Pixels per row.
    pub width: u32,
    /// Number of rows.
    pub height: u32,
}

/// The number of samples a buffer must hold for an image of a given shape.
struct SampleLayout {
    width: u32,
    height: u32,
    channels: usize,
}

impl SampleLayout {
    /// Accepts `length` only when it equals `width * height * channels`; `what` names the container
    /// in the error.
    fn check_length(&self, what: &str, length: usize) -> Result<()> {
        let expected = self.width as usize * self.height as usize * self.channels;
        if length == expected {
            Ok(())
        } else {
            Err(Error::Invalid(format!(
                "{what}: data length {len} does not match {} x {} x {} = {expected}",
                self.width,
                self.height,
                self.channels,
                len = length
            )))
        }
    }
}

/// Interleaved 16-bit RGB in the working encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgb16 {
    /// Pixels per row.
    pub width: u32,
    /// Number of rows.
    pub height: u32,
    /// Samples, three per pixel, row by row.
    pub data: Vec<u16>,
}

impl Rgb16 {
    /// An image of `width` x `height` pixels; fails when `data` is not three samples per pixel.
    pub fn new(width: u32, height: u32, data: Vec<u16>) -> Result<Self> {
        SampleLayout {
            width,
            height,
            channels: 3,
        }
        .check_length("Rgb16", data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// The width and height of the image.
    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// BT.709 luma of encoded values.
    pub fn luma(rgb: [f32; 3]) -> f32 {
        0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
    }

    /// Map a 16-bit code to [0, 1].
    pub fn unit_from_code(code: u16) -> f32 {
        code as f32 / 65535.0
    }

    /// Map [0, 1] back to a 16-bit code, rounding and clamping.
    pub fn code_from_unit(unit: f32) -> u16 {
        (unit * 65535.0).round().clamp(0.0, 65535.0) as u16
    }

    /// Average 2 x 2 blocks; odd trailing rows and columns are dropped.
    pub fn halved(&self) -> Rgb16 {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let at = |x: u32, y: u32, channel: usize| {
            let (x, y) = (x.min(self.width - 1), y.min(self.height - 1));
            self.data[(y as usize * self.width as usize + x as usize) * 3 + channel] as u32
        };
        let mut data = Vec::with_capacity(width as usize * height as usize * 3);
        for y in 0..height {
            for x in 0..width {
                for channel in 0..3 {
                    let sum = at(2 * x, 2 * y, channel)
                        + at(2 * x + 1, 2 * y, channel)
                        + at(2 * x, 2 * y + 1, channel)
                        + at(2 * x + 1, 2 * y + 1, channel);
                    data.push(((sum + 2) / 4) as u16);
                }
            }
        }
        Rgb16 {
            width,
            height,
            data,
        }
    }
}

/// Interleaved 8-bit RGBA, used for thumbnails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba8 {
    /// Pixels per row.
    pub width: u32,
    /// Number of rows.
    pub height: u32,
    /// Samples, four per pixel, row by row.
    pub data: Vec<u8>,
}

impl Rgba8 {
    /// An image of `width` x `height` pixels; fails when `data` is not four samples per pixel.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self> {
        SampleLayout {
            width,
            height,
            channels: 4,
        }
        .check_length("Rgba8", data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }
}

/// One float channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    /// Pixels per row.
    pub width: u32,
    /// Number of rows.
    pub height: u32,
    /// One sample per pixel, row by row.
    pub data: Vec<f32>,
}

impl Plane {
    /// A plane of `width` x `height` samples; fails when `data` has another length.
    pub fn new(width: u32, height: u32, data: Vec<f32>) -> Result<Self> {
        SampleLayout {
            width,
            height,
            channels: 1,
        }
        .check_length("Plane", data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }
}

/// `rows` full-width rows starting at row `y0`, `channels` floats per pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct StripF32 {
    /// Row of the whole image at which the strip starts.
    pub y0: u32,
    /// Number of rows in the strip.
    pub rows: u32,
    /// Pixels per row.
    pub width: u32,
    /// Floats per pixel.
    pub channels: u8,
    /// The samples, row by row.
    pub data: Vec<f32>,
}

impl StripF32 {
    /// A strip of `rows` rows from row `y0`; fails when `data` has another length.
    pub fn new(y0: u32, rows: u32, width: u32, channels: u8, data: Vec<f32>) -> Result<Self> {
        SampleLayout {
            width,
            height: rows,
            channels: channels as usize,
        }
        .check_length("StripF32", data.len())?;
        Ok(Self {
            y0,
            rows,
            width,
            channels,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every constructor refuses data of the wrong length and accepts the right one.
    #[test]
    fn constructors_reject_wrong_data_length() {
        assert!(Rgb16::new(2, 2, vec![0; 11]).is_err());
        assert!(Rgb16::new(2, 2, vec![0; 12]).is_ok());
        assert!(Rgba8::new(2, 2, vec![0; 15]).is_err());
        assert!(Rgba8::new(2, 2, vec![0; 16]).is_ok());
        assert!(Plane::new(3, 2, vec![0.0; 7]).is_err());
        assert!(Plane::new(3, 2, vec![0.0; 6]).is_ok());
        assert!(StripF32::new(4, 2, 3, 3, vec![0.0; 17]).is_err());
        assert!(StripF32::new(4, 2, 3, 3, vec![0.0; 18]).is_ok());
    }

    /// The luma weights are the BT.709 ones, and white has luma one.
    #[test]
    fn luma_uses_bt709_weights() {
        assert!((Rgb16::luma([1.0, 0.0, 0.0]) - 0.2126).abs() < 1e-6);
        assert!((Rgb16::luma([0.0, 1.0, 0.0]) - 0.7152).abs() < 1e-6);
        assert!((Rgb16::luma([0.0, 0.0, 1.0]) - 0.0722).abs() < 1e-6);
        assert!((Rgb16::luma([1.0, 1.0, 1.0]) - 1.0).abs() < 1e-6);
    }

    /// Every 16-bit code survives the trip to a float and back.
    #[test]
    fn u16_f32_roundtrip_is_exact() {
        for code in 0..=u16::MAX {
            assert_eq!(Rgb16::code_from_unit(Rgb16::unit_from_code(code)), code);
        }
    }
}
