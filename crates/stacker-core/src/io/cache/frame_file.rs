//! The on-disk format of one cached frame: a header block, the samples, zeros up to a whole
//! block, written with direct I/O and read back through a memory map.

use crate::Result;
use crate::image::Size;
use memmap2::Mmap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

/// Width and height as two `u32`, the data length in bytes as a `u64`, then
/// padding to a whole block: direct I/O and the mapping both want the data
/// to start on a 4096-byte boundary. The data is padded to a whole block too.
pub(super) const HEADER: usize = 4096;
/// Alignment of direct writes.
const BLOCK: usize = 4096;
/// Bytes written per request.
const CHUNK: usize = 8 << 20;

fn as_bytes(v: &[u16]) -> &[u8] {
    // SAFETY: u16 has no padding and any byte pattern is a valid u8.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

/// An aligned buffer for direct writes.
struct AlignedBuf {
    ptr: *mut u8,
    layout: std::alloc::Layout,
}

impl AlignedBuf {
    fn new(len: usize) -> Self {
        let layout = std::alloc::Layout::from_size_align(len, BLOCK).expect("valid layout");
        // SAFETY: the layout has a non-zero size.
        let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
        assert!(!ptr.is_null(), "out of memory");
        Self { ptr, layout }
    }

    fn as_mut(&mut self) -> &mut [u8] {
        // SAFETY: `ptr` owns `layout.size()` initialised (zeroed) bytes.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.layout.size()) }
    }
}

impl Drop for AlignedBuf {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout in `new`.
        unsafe { std::alloc::dealloc(self.ptr, self.layout) }
    }
}

/// Opens `path` for writing with `O_DIRECT` (`FILE_FLAG_NO_BUFFERING` on
/// Windows): the pages never enter the page
/// cache, so writing 4 GB of frames does not make the kernel reclaim (and
/// swap) memory the fusion needs.
fn open_direct(path: &Path) -> std::io::Result<File> {
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    #[cfg(windows)]
    use std::os::windows::fs::OpenOptionsExt;
    #[cfg(unix)]
    let flags = libc::O_DIRECT;
    #[cfg(windows)]
    let flags = 0x2000_0000; // FILE_FLAG_NO_BUFFERING
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(flags)
        .open(path)
}

fn open_buffered(path: &Path) -> std::io::Result<File> {
    File::create(path)
}

/// The file's bytes in order: the header block, the data, zeros up to a whole
/// block. Written in aligned chunks of `CHUNK`.
fn write_stream(file: &mut File, size: Size, data: &[u16]) -> std::io::Result<()> {
    let bytes = as_bytes(data);
    let total = HEADER + bytes.len().next_multiple_of(BLOCK);
    let mut header = [0u8; HEADER];
    header[..4].copy_from_slice(&size.width.to_ne_bytes());
    header[4..8].copy_from_slice(&size.height.to_ne_bytes());
    header[8..16].copy_from_slice(&(bytes.len() as u64).to_ne_bytes());
    let mut buf = AlignedBuf::new(CHUNK.min(total));
    let mut offset = 0;
    while offset < total {
        let n = buf.layout.size().min(total - offset);
        let chunk = &mut buf.as_mut()[..n];
        chunk.fill(0);
        for (i, b) in chunk
            .iter_mut()
            .enumerate()
            .take(HEADER.saturating_sub(offset))
        {
            *b = header[offset + i];
        }
        let data_start = offset.max(HEADER);
        let data_end = (offset + n).min(HEADER + bytes.len());
        if data_end > data_start {
            chunk[data_start - offset..data_end - offset]
                .copy_from_slice(&bytes[data_start - HEADER..data_end - HEADER]);
        }
        file.write_all(chunk)?;
        offset += n;
    }
    Ok(())
}

pub(super) fn write_raw(path: &Path, size: Size, data: &[u16]) -> Result<()> {
    write_raw_with(path, size, data, &open_direct)
}

/// [`write_raw`] with the way the file is opened for direct I/O given; a
/// platform that refuses direct I/O (`EINVAL`, as tmpfs does, at the open or at
/// the first write) gets the buffered write instead.
pub(super) fn write_raw_with(
    path: &Path,
    size: Size,
    data: &[u16],
    open: &dyn Fn(&Path) -> std::io::Result<File>,
) -> Result<()> {
    let refused = |e: &std::io::Error| {
        crate::platform::direct_io_refused(crate::platform::Os::current(), e.raw_os_error())
    };
    match open(path).and_then(|mut f| write_stream(&mut f, size, data)) {
        Ok(()) => Ok(()),
        Err(e) if refused(&e) => {
            let mut f = open_buffered(path)?;
            write_stream(&mut f, size, data)?;
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

pub(super) fn map(path: &Path) -> Result<Mmap> {
    let f = File::open(path)?;
    // SAFETY: the file is private to this run and never modified after it is written.
    Ok(unsafe { Mmap::map(&f)? })
}

pub(super) fn view(m: &Mmap) -> &[u16] {
    let len = u64::from_ne_bytes(m[8..16].try_into().expect("8 bytes")) as usize;
    // SAFETY: the mapping is page-aligned and the header a whole page.
    let (head, body, tail) = unsafe { m[HEADER..HEADER + len].align_to::<u16>() };
    debug_assert!(head.is_empty() && tail.is_empty());
    body
}

#[cfg(test)]
mod tests {
    use super::super::tests::{base, textured};
    use super::*;

    #[test]
    fn direct_write_falls_back_when_refused() {
        let base = base("fallback");
        let data = textured(3, 37, 29);
        let size = data.size();
        let path = base.join("f.rgb");
        // The platform refuses direct I/O at the open.
        write_raw_with(&path, size, &data.data, &|_| {
            Err(std::io::Error::from_raw_os_error(libc::EINVAL))
        })
        .unwrap();
        assert_eq!(view(&map(&path).unwrap()), &data.data[..]);
        // The real direct path gives the same bytes.
        let path3 = base.join("h.rgb");
        write_raw(&path3, size, &data.data).unwrap();
        assert_eq!(view(&map(&path3).unwrap()), &data.data[..]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
