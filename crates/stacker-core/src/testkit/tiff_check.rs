//! A small classic-TIFF IFD reader, independent of libvips, so export tests
//! do not ask libvips to grade its own output.

use crate::{Error, Result};
use std::path::Path;

/// Tags of the first IFD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TiffTags {
    /// The image width in pixels (tag 256).
    pub width: u32,
    /// The image height in pixels (tag 257).
    pub height: u32,
    /// The bits of each sample, one entry per sample (tag 258).
    pub bits_per_sample: Vec<u16>,
    /// The number of samples of a pixel (tag 277).
    pub samples_per_pixel: u16,
    /// 1 none, 8 deflate.
    pub compression: u16,
    /// 1 when the tag is absent (no predictor).
    pub predictor: u16,
    /// The photometric interpretation (tag 262).
    pub photometric: u16,
    /// The embedded ICC profile (tag 34675), when the file has one.
    pub icc: Option<Vec<u8>>,
}

/// The bytes of a TIFF file and their byte order.
struct Reader<'a> {
    /// The whole file.
    bytes: &'a [u8],
    /// True for big-endian files (`MM`).
    big: bool,
}

impl Reader<'_> {
    /// The two bytes at `at`, as a number in the byte order of the file.
    fn u16(&self, at: usize) -> Result<u16> {
        let bytes = <[u8; 2]>::try_from(self.slice(at, 2)?)
            .map_err(|_| Error::Invalid("TIFF data out of range".into()))?;
        Ok(if self.big {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    }

    /// The four bytes at `at`, as a number in the byte order of the file.
    fn u32(&self, at: usize) -> Result<u32> {
        let bytes = <[u8; 4]>::try_from(self.slice(at, 4)?)
            .map_err(|_| Error::Invalid("TIFF data out of range".into()))?;
        Ok(if self.big {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    }

    /// The `length` bytes at `at`, or an error when they lie outside the file.
    fn slice(&self, at: usize, length: usize) -> Result<&[u8]> {
        self.bytes
            .get(at..at + length)
            .ok_or_else(|| Error::Invalid("TIFF data out of range".into()))
    }
}

impl TiffTags {
    /// Read the tags of the first IFD of a classic TIFF in either byte order.
    pub fn read(path: &Path) -> Result<TiffTags> {
        let bytes = std::fs::read(path)?;
        let big = match bytes.get(..2) {
            Some(b"MM") => true,
            Some(b"II") => false,
            _ => return Err(Error::Invalid("not a TIFF file".into())),
        };
        let reader = Reader { bytes: &bytes, big };
        if reader.u16(2)? != 42 {
            return Err(Error::Invalid(
                "not a classic TIFF (magic is not 42)".into(),
            ));
        }
        let directory = reader.u32(4)? as usize;
        let count = reader.u16(directory)? as usize;

        let mut tags = TiffTags {
            width: 0,
            height: 0,
            bits_per_sample: Vec::new(),
            samples_per_pixel: 0,
            compression: 1,
            predictor: 1,
            photometric: 0,
            icc: None,
        };
        for index in 0..count {
            tags.read_entry(&reader, directory + 2 + 12 * index)?;
        }
        Ok(tags)
    }

    /// Read the directory entry at `entry` and store the tag it holds, when it is one of
    /// the tags that `TiffTags` keeps.
    fn read_entry(&mut self, reader: &Reader<'_>, entry: usize) -> Result<()> {
        let (tag, kind, count) = (
            reader.u16(entry)?,
            reader.u16(entry + 2)?,
            reader.u32(entry + 4)? as usize,
        );
        let unit = match kind {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => return Ok(()),
        };
        // Values of up to four bytes sit in the entry itself.
        let at = if unit * count <= 4 {
            entry + 8
        } else {
            reader.u32(entry + 8)? as usize
        };
        let value = |index: usize| -> Result<u32> {
            match kind {
                3 => Ok(reader.u16(at + 2 * index)? as u32),
                _ => reader.u32(at + 4 * index),
            }
        };
        match tag {
            256 => self.width = value(0)?,
            257 => self.height = value(0)?,
            258 => {
                self.bits_per_sample = (0..count)
                    .map(|index| reader.u16(at + 2 * index))
                    .collect::<Result<_>>()?
            }
            259 => self.compression = value(0)? as u16,
            262 => self.photometric = value(0)? as u16,
            277 => self.samples_per_pixel = value(0)? as u16,
            317 => self.predictor = value(0)? as u16,
            34675 => self.icc = Some(reader.slice(at, count)?.to_vec()),
            _ => {}
        }
        Ok(())
    }
}
