//! A small classic-TIFF IFD reader, independent of libvips, so export tests
//! do not ask libvips to grade its own output.

use crate::{Error, Result};
use std::path::Path;

/// Tags of the first IFD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TiffTags {
    pub width: u32,
    pub height: u32,
    pub bits_per_sample: Vec<u16>,
    pub samples_per_pixel: u16,
    /// 1 none, 8 deflate.
    pub compression: u16,
    /// 1 when the tag is absent (no predictor).
    pub predictor: u16,
    pub photometric: u16,
    pub icc: Option<Vec<u8>>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    big: bool,
}

impl Reader<'_> {
    fn u16(&self, at: usize) -> Result<u16> {
        let b: [u8; 2] = self.slice(at, 2)?.try_into().unwrap();
        Ok(if self.big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    }

    fn u32(&self, at: usize) -> Result<u32> {
        let b: [u8; 4] = self.slice(at, 4)?.try_into().unwrap();
        Ok(if self.big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    }

    fn slice(&self, at: usize, len: usize) -> Result<&[u8]> {
        self.bytes
            .get(at..at + len)
            .ok_or_else(|| Error::Invalid("TIFF data out of range".into()))
    }
}

/// Read the tags of the first IFD of a classic TIFF in either byte order.
pub fn read_tags(path: &Path) -> Result<TiffTags> {
    let bytes = std::fs::read(path)?;
    let big = match bytes.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return Err(Error::Invalid("not a TIFF file".into())),
    };
    let r = Reader { bytes: &bytes, big };
    if r.u16(2)? != 42 {
        return Err(Error::Invalid(
            "not a classic TIFF (magic is not 42)".into(),
        ));
    }
    let ifd = r.u32(4)? as usize;
    let count = r.u16(ifd)? as usize;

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
    for i in 0..count {
        let e = ifd + 2 + 12 * i;
        let (tag, ty, n) = (r.u16(e)?, r.u16(e + 2)?, r.u32(e + 4)? as usize);
        let unit = match ty {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 => 4,
            5 | 10 | 12 => 8,
            _ => continue,
        };
        // Values of up to four bytes sit in the entry itself.
        let at = if unit * n <= 4 {
            e + 8
        } else {
            r.u32(e + 8)? as usize
        };
        let value = |k: usize| -> Result<u32> {
            match ty {
                3 => Ok(r.u16(at + 2 * k)? as u32),
                _ => r.u32(at + 4 * k),
            }
        };
        match tag {
            256 => tags.width = value(0)?,
            257 => tags.height = value(0)?,
            258 => {
                tags.bits_per_sample = (0..n).map(|k| r.u16(at + 2 * k)).collect::<Result<_>>()?
            }
            259 => tags.compression = value(0)? as u16,
            262 => tags.photometric = value(0)? as u16,
            277 => tags.samples_per_pixel = value(0)? as u16,
            317 => tags.predictor = value(0)? as u16,
            34675 => tags.icc = Some(r.slice(at, n)?.to_vec()),
            _ => {}
        }
    }
    Ok(tags)
}
