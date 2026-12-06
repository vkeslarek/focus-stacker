//! RAW decoding with the AD-001 parameters: `output_bps = 16`,
//! `no_auto_bright = 1`, `use_camera_wb = 1`; everything else stays at the
//! LibRaw defaults (BT.709 gamma 0.45/4.5, sRGB primaries).

use crate::Result;
pub use crate::ffi::libraw::AppliedParameters;
use crate::ffi::libraw::LibRawHandle;
use crate::io::metadata::{FileKind, FrameMetadata, TimeSource};
use std::path::Path;

/// Reads camera RAW files through LibRaw; every call opens the file, reads and closes it.
pub struct RawDecoder;

impl RawDecoder {
    /// Decode to 16-bit RGB in the working encoding. `half_size` skips the
    /// interpolation and halves both sides.
    pub fn decode(path: &Path, half_size: bool) -> Result<crate::image::Rgb16> {
        LibRawHandle::open(path)?.decode(half_size)
    }

    /// The parameters LibRaw holds after our configuration, read back from its
    /// own `params` struct.
    pub fn applied_parameters(path: &Path) -> Result<AppliedParameters> {
        Ok(LibRawHandle::open(path)?.applied_parameters())
    }

    /// Metadata from `open_file` only; no unpack.
    pub fn metadata(path: &Path) -> Result<FrameMetadata> {
        let facts = LibRawHandle::open(path)?.facts();
        let (mut width, mut height) = (facts.width, facts.height);
        // flip 5..=8 rotate by 90 degrees; dcraw_process applies it to the output.
        if facts.orientation & 4 != 0 {
            std::mem::swap(&mut width, &mut height);
        }
        let (capture_time, time_source) = if facts.capture_time > 0 {
            (facts.capture_time, TimeSource::Exif)
        } else {
            let modified_time = std::fs::metadata(path)?
                .modified()?
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_secs() as i64);
            (modified_time, TimeSource::FileModified)
        };
        Ok(FrameMetadata {
            kind: FileKind::Raw,
            capture_time,
            time_source,
            camera: facts.camera,
            lens: facts.lens,
            focal_length_millimetres: facts.focal_length,
            width,
            height,
        })
    }

    /// The embedded JPEG preview, as JPEG bytes.
    pub fn embedded_preview(path: &Path) -> Result<Vec<u8>> {
        LibRawHandle::open(path)?.embedded_preview()
    }
}
