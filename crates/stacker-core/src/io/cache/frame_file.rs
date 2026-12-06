//! The on-disk format of one cached frame: a header block, the samples, zeros up to a whole
//! block, written with direct I/O and read back through a memory map.

use crate::Result;
use crate::ffi::memory::{AlignedBuffer, BLOCK, DirectFile, MappedFile};
use crate::image::Size;
use std::fs::File;
use std::io::Write;
use std::path::Path;

/// Width and height as two `u32`, the data length in bytes as a `u64`, then
/// padding to a whole block: direct I/O and the mapping both want the data
/// to start on a 4096-byte boundary. The data is padded to a whole block too.
pub(super) const HEADER: usize = 4096;
/// Bytes written per request.
const CHUNK: usize = 8 << 20;

/// One cached frame: its size and the mapping of its file.
pub(super) struct FrameFile {
    /// The size of the frame in pixels.
    pub(super) size: Size,
    /// Interleaved RGB for a colour cache, luminance for a luminance-only one.
    data: MappedFile,
}

impl FrameFile {
    /// The file's bytes in order: the header block, the data, zeros up to a whole
    /// block. Written in aligned chunks of `CHUNK`.
    fn write_stream(file: &mut File, size: Size, data: &[u16]) -> std::io::Result<()> {
        let bytes = AlignedBuffer::bytes_of(data);
        let total = HEADER + bytes.len().next_multiple_of(BLOCK);
        let mut header = [0u8; HEADER];
        header[..4].copy_from_slice(&size.width.to_ne_bytes());
        header[4..8].copy_from_slice(&size.height.to_ne_bytes());
        header[8..16].copy_from_slice(&(bytes.len() as u64).to_ne_bytes());
        let mut buffer = AlignedBuffer::new(CHUNK.min(total));
        let mut offset = 0;
        while offset < total {
            let count = buffer.byte_count().min(total - offset);
            let chunk = &mut buffer.as_mutable_bytes()[..count];
            chunk.fill(0);
            for (index, byte) in chunk
                .iter_mut()
                .enumerate()
                .take(HEADER.saturating_sub(offset))
            {
                *byte = header[offset + index];
            }
            let data_start = offset.max(HEADER);
            let data_end = (offset + count).min(HEADER + bytes.len());
            if data_end > data_start {
                chunk[data_start - offset..data_end - offset]
                    .copy_from_slice(&bytes[data_start - HEADER..data_end - HEADER]);
            }
            file.write_all(chunk)?;
            offset += count;
        }
        Ok(())
    }

    /// Writes `data` to `path` in the frame format, with direct I/O.
    pub(super) fn write(path: &Path, size: Size, data: &[u16]) -> Result<()> {
        Self::write_with(path, size, data, &DirectFile::open_direct)
    }

    /// [`FrameFile::write`] with the way the file is opened for direct I/O given; a
    /// platform that refuses direct I/O (`EINVAL`, as tmpfs does, at the open or at
    /// the first write) gets the buffered write instead.
    pub(super) fn write_with(
        path: &Path,
        size: Size,
        data: &[u16],
        open: &dyn Fn(&Path) -> std::io::Result<File>,
    ) -> Result<()> {
        let refused = |error: &std::io::Error| {
            crate::platform::Os::current().direct_io_refused(error.raw_os_error())
        };
        match open(path).and_then(|mut file| Self::write_stream(&mut file, size, data)) {
            Ok(()) => Ok(()),
            Err(error) if refused(&error) => {
                let mut file = DirectFile::open_buffered(path)?;
                Self::write_stream(&mut file, size, data)?;
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Maps the frame file at `path`, which holds a frame of `size`.
    pub(super) fn open(path: &Path, size: Size) -> Result<Self> {
        Ok(Self {
            size,
            data: MappedFile::open(path)?,
        })
    }

    /// The samples of the frame, as a view of the mapping.
    pub(super) fn samples(&self) -> &[u16] {
        let length =
            u64::from_ne_bytes(self.data.bytes()[8..16].try_into().expect("8 bytes")) as usize;
        self.data.samples(HEADER, length)
    }

    /// The size of the file in bytes.
    pub(super) fn byte_count(&self) -> usize {
        self.data.byte_count()
    }

    /// The mapping of the file, for page advice.
    pub(super) fn mapped_file(&self) -> &MappedFile {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::CacheFixture;
    use super::*;

    /// When direct I/O is refused, the frame is written through the normal path and reads back.
    #[test]
    fn direct_write_falls_back_when_refused() {
        let base = CacheFixture::base("fallback");
        let data = CacheFixture::textured(3, 37, 29);
        let size = data.size();
        let path = base.join("f.rgb");
        // The platform refuses direct I/O at the open.
        FrameFile::write_with(&path, size, &data.data, &|_| {
            Err(std::io::Error::from_raw_os_error(libc::EINVAL))
        })
        .unwrap();
        assert_eq!(
            FrameFile::open(&path, size).unwrap().samples(),
            &data.data[..]
        );
        // The real direct path gives the same bytes.
        let path3 = base.join("h.rgb");
        FrameFile::write(&path3, size, &data.data).unwrap();
        assert_eq!(
            FrameFile::open(&path3, size).unwrap().samples(),
            &data.data[..]
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
