//! The only pixel containers in core.
//!
//! `Rgb16` holds the working encoding: BT.709-encoded values with sRGB
//! primaries, interleaved RGB.

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

fn check_len(what: &str, width: u32, height: u32, channels: usize, len: usize) -> Result<()> {
    let expected = width as usize * height as usize * channels;
    if len == expected {
        Ok(())
    } else {
        Err(Error::Invalid(format!(
            "{what}: data length {len} does not match {width} x {height} x {channels} = {expected}"
        )))
    }
}

/// Interleaved 16-bit RGB in the working encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgb16 {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u16>,
}

impl Rgb16 {
    pub fn new(width: u32, height: u32, data: Vec<u16>) -> Result<Self> {
        check_len("Rgb16", width, height, 3, data.len())?;
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

/// Interleaved 8-bit RGBA, used for thumbnails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba8 {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Rgba8 {
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self> {
        check_len("Rgba8", width, height, 4, data.len())?;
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
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
}

impl Plane {
    pub fn new(width: u32, height: u32, data: Vec<f32>) -> Result<Self> {
        check_len("Plane", width, height, 1, data.len())?;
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
    pub y0: u32,
    pub rows: u32,
    pub width: u32,
    pub channels: u8,
    pub data: Vec<f32>,
}

impl StripF32 {
    pub fn new(y0: u32, rows: u32, width: u32, channels: u8, data: Vec<f32>) -> Result<Self> {
        check_len("StripF32", width, rows, channels as usize, data.len())?;
        Ok(Self {
            y0,
            rows,
            width,
            channels,
            data,
        })
    }
}

/// BT.709 luma of encoded values.
pub fn luma(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// Map a 16-bit code to [0, 1].
pub fn u16_to_f32(v: u16) -> f32 {
    v as f32 / 65535.0
}

/// Map [0, 1] back to a 16-bit code, rounding and clamping.
pub fn f32_to_u16(v: f32) -> u16 {
    (v * 65535.0).round().clamp(0.0, 65535.0) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn luma_uses_bt709_weights() {
        assert!((luma([1.0, 0.0, 0.0]) - 0.2126).abs() < 1e-6);
        assert!((luma([0.0, 1.0, 0.0]) - 0.7152).abs() < 1e-6);
        assert!((luma([0.0, 0.0, 1.0]) - 0.0722).abs() < 1e-6);
        assert!((luma([1.0, 1.0, 1.0]) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn u16_f32_roundtrip_is_exact() {
        for v in 0..=u16::MAX {
            assert_eq!(f32_to_u16(u16_to_f32(v)), v);
        }
    }
}
