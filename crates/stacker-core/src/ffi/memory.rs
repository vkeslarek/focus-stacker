//! Memory the frame cache asks the operating system for: aligned buffers, memory-mapped files and
//! direct file I/O. Every `unsafe` block of the cache lives here.

use memmap2::Mmap;
use std::fs::File;
use std::path::Path;

/// Alignment of direct writes.
pub(crate) const BLOCK: usize = 4096;

/// An aligned buffer for direct writes.
pub(crate) struct AlignedBuffer {
    pointer: *mut u8,
    layout: std::alloc::Layout,
}

impl AlignedBuffer {
    /// A zeroed buffer of `length` bytes, aligned to [`BLOCK`].
    pub(crate) fn new(length: usize) -> Self {
        assert!(length > 0, "an aligned buffer needs a non-zero length");
        let layout = std::alloc::Layout::from_size_align(length, BLOCK).expect("valid layout");
        // SAFETY: the layout has a non-zero size.
        let pointer = unsafe { std::alloc::alloc_zeroed(layout) };
        assert!(!pointer.is_null(), "out of memory");
        Self { pointer, layout }
    }

    /// The size of the buffer in bytes.
    pub(crate) fn byte_count(&self) -> usize {
        self.layout.size()
    }

    /// The bytes of the buffer, for writing.
    pub(crate) fn as_mutable_bytes(&mut self) -> &mut [u8] {
        // SAFETY: `pointer` owns `layout.size()` initialised (zeroed) bytes.
        unsafe { std::slice::from_raw_parts_mut(self.pointer, self.layout.size()) }
    }

    /// The bytes of 16-bit samples, in native byte order.
    pub(crate) fn bytes_of(samples: &[u16]) -> &[u8] {
        // SAFETY: u16 has no padding and any byte pattern is a valid u8.
        unsafe {
            std::slice::from_raw_parts(samples.as_ptr().cast(), std::mem::size_of_val(samples))
        }
    }
}

impl Drop for AlignedBuffer {
    fn drop(&mut self) {
        // SAFETY: allocated with this layout in `new`.
        unsafe { std::alloc::dealloc(self.pointer, self.layout) }
    }
}

/// A read-only memory map of a file.
pub(crate) struct MappedFile {
    map: Mmap,
}

impl MappedFile {
    /// Maps the file at `path`. The file must not be modified while it is mapped.
    pub(crate) fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path)?;
        // SAFETY: the file is private to this run (a cache file, or a camera original) and is
        // never modified after it is written.
        Ok(Self {
            map: unsafe { Mmap::map(&file)? },
        })
    }

    /// The size of the file in bytes.
    pub(crate) fn byte_count(&self) -> usize {
        self.map.len()
    }

    /// The bytes of the file.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.map
    }

    /// The `count` bytes from `start` as 16-bit samples.
    pub(crate) fn samples(&self, start: usize, count: usize) -> &[u16] {
        // SAFETY: the mapping is page-aligned and the header a whole page.
        let (head, body, tail) = unsafe { self.map[start..start + count].align_to::<u16>() };
        debug_assert!(head.is_empty() && tail.is_empty());
        body
    }

    /// Asks the kernel to read `length` bytes from `start` in ahead of use, in one large sequential
    /// request, instead of faulting the pages in one by one. It does nothing on Windows, where
    /// page advice does not exist.
    pub(crate) fn read_ahead(&self, start: usize, length: usize) {
        #[cfg(unix)]
        {
            let _ = self
                .map
                .advise_range(memmap2::Advice::Sequential, start, length);
            let _ = self
                .map
                .advise_range(memmap2::Advice::WillNeed, start, length);
        }
        #[cfg(not(unix))]
        let _ = (start, length);
    }

    /// Tells the kernel the `length` bytes from `start` (whole pages) are no longer needed; they
    /// are read from the file again if touched.
    #[cfg(unix)]
    pub(crate) fn release(&self, start: usize, length: usize) {
        // SAFETY: the mapping is a read-only view of a file that is never
        // modified; dropping its pages only makes the next access reload
        // them from the file.
        let _ = unsafe {
            self.map
                .unchecked_advise_range(memmap2::UncheckedAdvice::DontNeed, start, length)
        };
    }
}

/// Files opened for writing with or without the page cache.
pub(crate) struct DirectFile;

impl DirectFile {
    /// Opens `path` for writing with `O_DIRECT` (`FILE_FLAG_NO_BUFFERING` on
    /// Windows): the pages never enter the page
    /// cache, so writing 4 GB of frames does not make the kernel reclaim (and
    /// swap) memory the fusion needs.
    pub(crate) fn open_direct(path: &Path) -> std::io::Result<File> {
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

    /// Opens `path` for writing through the page cache.
    pub(crate) fn open_buffered(path: &Path) -> std::io::Result<File> {
        File::create(path)
    }
}
