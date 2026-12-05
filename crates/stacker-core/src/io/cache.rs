//! The frame cache: every frame of a group is decoded once into a raw file
//! (interleaved RGB u16) under `$XDG_CACHE_HOME/focus-stacker/<run>/`, and
//! read back through `mmap` (design.md "Frame cache"). Luminance is computed
//! from the RGB rows where it is needed. Alignment, outlier detection and
//! fusion read the cache and never decode. Files are written with direct I/O,
//! so they never fill the page cache, and consumed ranges are released with
//! `madvise(DONTNEED)`, so the resident size stays near the working set.

use crate::align::model::Transform;
use crate::align::resample::{resample_luma_view, resample_strip_view};
use crate::fusion::strips::{AlignedFrame, AlignedFrames, StripSpan};
use crate::image::{Plane, Rect, Rgb16, Size, StripF32};
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, Progress};
use crate::{Error, Result};
use memmap2::Mmap;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::{Duration, SystemTime};

/// Width and height as two `u32`, the data length in bytes as a `u64`, then
/// padding to a whole block: direct I/O and the mapping both want the data
/// to start on a 4096-byte boundary. The data is padded to a whole block too.
const HEADER: usize = 4096;
/// Alignment of direct writes.
const BLOCK: usize = 4096;
/// Bytes written per request.
const CHUNK: usize = 8 << 20;
/// Directories older than this are leftovers of a run that was killed.
const STALE_AFTER: Duration = Duration::from_secs(24 * 3600);
/// Frames decoded at the same time unless the caller says otherwise
/// (LibRaw is single-threaded per image).
pub const DECODE_THREADS: usize = 4;

/// Frames decoded at the same time when the cache keeps colour: each worker
/// then also holds a full RGB frame, so one fewer keeps the 5 GB bound.
pub const COLOUR_DECODE_THREADS: usize = 3;

/// The decode workers for a cache that keeps colour or luminance only.
pub fn decode_threads(colour: bool) -> usize {
    if colour {
        COLOUR_DECODE_THREADS
    } else {
        DECODE_THREADS
    }
}

struct Cached {
    size: Size,
    /// Interleaved RGB for a colour cache, luminance for a luminance-only one.
    data: Mmap,
}

/// The decoded frames of one group, on disk and mapped. The directory is
/// removed when the cache is dropped.
pub struct FrameCache {
    dir: PathBuf,
    frames: Vec<Cached>,
    /// Whether the files hold RGB (else luminance only; colour is decoded again
    /// from `sources` when a fusion needs it).
    colour: bool,
    /// The source of each cache frame, kept for a luminance-only cache.
    sources: Vec<Arc<dyn FrameSource>>,
    /// How many luminance planes were computed (for tests and diagnostics).
    luma_runs: AtomicUsize,
}

/// What building a cache found: the cache holds the frames that decoded, in
/// order; `kept[i]` is the source index of cache frame `i`.
pub struct Built {
    pub cache: FrameCache,
    pub kept: Vec<usize>,
    /// Source index and the decoder's message of each frame left out.
    pub dropped: Vec<(usize, String)>,
}

/// `$XDG_CACHE_HOME/focus-stacker`, else `~/.cache/focus-stacker`; on Windows
/// `%LOCALAPPDATA%\focus-stacker\cache`.
pub fn cache_base() -> Result<PathBuf> {
    let get = |k: &str| std::env::var(k).ok();
    crate::platform::cache_base_for(crate::platform::Os::current(), &get)
}

/// [`cache_base`] for given values of the two environment variables.
pub fn cache_base_from(xdg_cache_home: Option<&str>, home: Option<&str>) -> Result<PathBuf> {
    match (xdg_cache_home.filter(|v| !v.is_empty()), home) {
        (Some(xdg), _) => Ok(Path::new(xdg).join("focus-stacker")),
        (None, Some(home)) if !home.is_empty() => {
            Ok(Path::new(home).join(".cache").join("focus-stacker"))
        }
        _ => Err(Error::Invalid(
            "no cache directory: neither XDG_CACHE_HOME nor HOME is set".into(),
        )),
    }
}

/// Removes the run directories of `base` last modified more than `max_age` ago.
pub fn clean_stale(base: &Path, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > max_age));
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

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

fn write_raw(path: &Path, size: Size, data: &[u16]) -> Result<()> {
    write_raw_with(path, size, data, &open_direct)
}

/// [`write_raw`] with the way the file is opened for direct I/O given; a
/// platform that refuses direct I/O (`EINVAL`, as tmpfs does, at the open or at
/// the first write) gets the buffered write instead.
fn write_raw_with(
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

fn map(path: &Path) -> Result<Mmap> {
    let f = File::open(path)?;
    // SAFETY: the file is private to this run and never modified after it is written.
    Ok(unsafe { Mmap::map(&f)? })
}

fn view(m: &Mmap) -> &[u16] {
    let len = u64::from_ne_bytes(m[8..16].try_into().expect("8 bytes")) as usize;
    // SAFETY: the mapping is page-aligned and the header a whole page.
    let (head, body, tail) = unsafe { m[HEADER..HEADER + len].align_to::<u16>() };
    debug_assert!(head.is_empty() && tail.is_empty());
    body
}

static DECODE_NS: AtomicU64 = AtomicU64::new(0);
static WRITE_NS: AtomicU64 = AtomicU64::new(0);

/// Seconds spent decoding and writing the cache files since the last call,
/// summed over the decode threads (so it can exceed the wall time).
pub fn take_build_times() -> (f64, f64) {
    let secs = |a: &AtomicU64| Duration::from_nanos(a.swap(0, Ordering::Relaxed)).as_secs_f64();
    (secs(&DECODE_NS), secs(&WRITE_NS))
}

static RUN: AtomicU64 = AtomicU64::new(0);
static CLEANED: Once = Once::new();

impl FrameCache {
    /// Decodes every source once, `threads` at a time, into the default cache
    /// directory. Fails when a frame cannot be decoded.
    pub fn build(
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        cancel: &CancelToken,
    ) -> Result<FrameCache> {
        let base = cache_base()?;
        CLEANED.call_once(|| clean_stale(&base, STALE_AFTER));
        Self::build_in(&base, sources, threads, cancel)
    }

    /// [`FrameCache::build`] under `base`.
    pub fn build_in(
        base: &Path,
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        cancel: &CancelToken,
    ) -> Result<FrameCache> {
        let built = Self::build_dropping_in(base, sources, threads, cancel, &|_| {})?;
        match built.dropped.into_iter().next() {
            Some((k, reason)) => Err(Error::Invalid(format!(
                "{} cannot be decoded: {reason}",
                sources[k].name()
            ))),
            None => Ok(built.cache),
        }
    }

    /// Like [`FrameCache::build`], but a frame that fails to decode is left out
    /// (and reported in `dropped`) instead of failing the build. `progress`
    /// hears of every frame handled.
    pub fn build_dropping(
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        cancel: &CancelToken,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Built> {
        let base = cache_base()?;
        CLEANED.call_once(|| clean_stale(&base, STALE_AFTER));
        Self::build_dropping_in(&base, sources, threads, cancel, progress)
    }

    pub fn build_dropping_in(
        base: &Path,
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        cancel: &CancelToken,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Built> {
        Self::build_with(base, sources, threads, true, cancel, progress)
    }

    /// [`FrameCache::build_dropping`] that writes luminance only when `colour`
    /// is false: for a fusion that decodes colour again itself.
    pub fn build_dropping_for(
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        colour: bool,
        cancel: &CancelToken,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Built> {
        let base = cache_base()?;
        CLEANED.call_once(|| clean_stale(&base, STALE_AFTER));
        Self::build_with(&base, sources, threads, colour, cancel, progress)
    }

    /// The general build: under `base`, with or without colour.
    pub fn build_with(
        base: &Path,
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        colour: bool,
        cancel: &CancelToken,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Built> {
        cancel.check()?;
        let run = format!(
            "run-{}-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        );
        let dir = base.join(run);
        std::fs::create_dir_all(&dir)?;
        // From here on every exit removes the directory.
        let mut cache = FrameCache {
            dir,
            frames: Vec::new(),
            colour,
            sources: Vec::new(),
            luma_runs: AtomicUsize::new(0),
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()
            .map_err(|e| Error::Invalid(format!("cannot start the decoding threads: {e}")))?;
        let done = Mutex::new(0usize);
        let n = sources.len();
        let dir = cache.dir.clone();
        let results: Vec<Result<Outcome>> = pool.install(|| {
            (0..n)
                .into_par_iter()
                .map(|k| {
                    cancel.check()?;
                    let r = decode_to_files(&dir, k, &*sources[k], colour);
                    if let Ok(mut d) = done.lock() {
                        *d += 1;
                        progress(Progress::new(*d, n));
                    }
                    r
                })
                .collect()
        });
        let (mut kept, mut dropped) = (Vec::new(), Vec::new());
        for (k, r) in results.into_iter().enumerate() {
            match r? {
                Outcome::Frame(frame) => {
                    kept.push(k);
                    cache.frames.push(frame);
                    if !colour {
                        cache.sources.push(sources[k].clone());
                    }
                }
                Outcome::Failed(reason) => dropped.push((k, reason)),
            }
        }
        cancel.check()?;
        Ok(Built {
            cache,
            kept,
            dropped,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn size(&self, k: usize) -> Size {
        self.frames[k].size
    }

    /// Rows `y0 .. y0 + rows` of frame `k`, interleaved RGB.
    pub fn rgb_rows(&self, k: usize, y0: u32, rows: u32) -> &[u16] {
        assert!(self.colour, "a luminance-only cache holds no colour");
        let f = &self.frames[k];
        let row = f.size.width as usize * 3;
        &view(&f.data)[y0 as usize * row..(y0 + rows) as usize * row]
    }

    /// The whole frame as a view of the mapping.
    pub fn rgb(&self, k: usize) -> &[u16] {
        assert!(self.colour, "a luminance-only cache holds no colour");
        view(&self.frames[k].data)
    }

    /// Whether the cache holds colour (else luminance only).
    pub fn has_colour(&self) -> bool {
        self.colour
    }

    /// The source of cache frame `k`, for a luminance-only cache.
    pub fn source(&self, k: usize) -> Option<&Arc<dyn FrameSource>> {
        self.sources.get(k)
    }

    /// The luminance plane of frame `k` as stored (luminance-only cache).
    pub fn luma_view(&self, k: usize) -> Option<&[u16]> {
        (!self.colour).then(|| view(&self.frames[k].data))
    }

    /// BT.709 luminance of frame `k`, one u16 per pixel, computed from the
    /// RGB rows; the frame's pages are released afterwards.
    pub fn luma(&self, k: usize) -> Vec<u16> {
        self.luma_runs.fetch_add(1, Ordering::Relaxed);
        self.read_ahead(k, 0, self.frames[k].size.height);
        if !self.colour {
            let lum = view(&self.frames[k].data).to_vec();
            self.release(k);
            return lum;
        }
        let lum: Vec<u16> = self
            .rgb(k)
            .par_chunks(3 * 4096)
            .flat_map_iter(|chunk| {
                chunk.as_chunks::<3>().0.iter().map(|p| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(p[0]),
                        Rgb16::unit_from_code(p[1]),
                        Rgb16::unit_from_code(p[2]),
                    ]);
                    (y * 65535.0).round().clamp(0.0, 65535.0) as u16
                })
            })
            .collect();
        self.release(k);
        lum
    }

    /// Luminance of frame `k` as a float plane, 0..=1, full resolution.
    pub fn luma_plane(&self, k: usize) -> Plane {
        let s = self.frames[k].size;
        Plane {
            width: s.width,
            height: s.height,
            data: self
                .luma(k)
                .into_iter()
                .map(Rgb16::unit_from_code)
                .collect(),
        }
    }

    /// How many luminance planes this cache has computed.
    pub fn luma_computations(&self) -> usize {
        self.luma_runs.load(Ordering::Relaxed)
    }

    /// Asks the kernel to read rows `y0 .. y0 + rows` of frame `k` in ahead
    /// of use, in one large sequential request, instead of faulting the
    /// pages in one by one.
    pub fn read_ahead(&self, k: usize, y0: u32, rows: u32) {
        let f = &self.frames[k];
        let row = self.row_bytes(k);
        let start = (HEADER + y0 as usize * row) / 4096 * 4096;
        let end = (HEADER + (y0 + rows) as usize * row).min(f.data.len());
        // Page advice exists on Unix only; on Windows this does nothing.
        #[cfg(unix)]
        if end > start {
            let _ = f
                .data
                .advise_range(memmap2::Advice::Sequential, start, end - start);
            let _ = f
                .data
                .advise_range(memmap2::Advice::WillNeed, start, end - start);
        }
        #[cfg(not(unix))]
        let _ = (f, start, end);
    }

    /// Bytes of one row of the stored frame.
    fn row_bytes(&self, k: usize) -> usize {
        self.frames[k].size.width as usize * if self.colour { 6 } else { 2 }
    }

    /// Tells the kernel the pages of frame `k` are no longer needed; they are
    /// read from the file again if touched.
    pub fn release(&self, k: usize) {
        let m = &self.frames[k].data;
        self.release_bytes(k, 0, m.len());
    }

    /// [`FrameCache::release`] for rows `y0 .. y0 + rows` only.
    pub fn release_rows(&self, k: usize, y0: u32, rows: u32) {
        let row = self.row_bytes(k);
        self.release_bytes(k, HEADER + y0 as usize * row, rows as usize * row);
    }

    #[cfg(not(unix))]
    fn release_bytes(&self, _k: usize, _offset: usize, _len: usize) {}

    #[cfg(unix)]
    fn release_bytes(&self, k: usize, offset: usize, len: usize) {
        const PAGE: usize = 4096;
        let m = &self.frames[k].data;
        // Whole pages inside the range only.
        let start = offset.div_ceil(PAGE) * PAGE;
        let end = ((offset + len).min(m.len()) / PAGE) * PAGE;
        if end > start {
            // SAFETY: the mapping is a read-only view of a file that is never
            // modified; dropping its pages only makes the next access reload
            // them from the file.
            let _ = unsafe {
                m.unchecked_advise_range(memmap2::UncheckedAdvice::DontNeed, start, end - start)
            };
        }
    }

    /// Luminance reduced (area-resampled) so its long side is `long_side`; the
    /// full plane when it is not longer.
    pub fn luma_reduced(&self, k: usize, long_side: u32) -> Plane {
        let plane = self.luma_plane(k);
        let long = plane.width.max(plane.height);
        if long <= long_side {
            return plane;
        }
        let f = long_side as f64 / long as f64;
        plane.resize_area(
            (plane.width as f64 * f).round() as u32,
            (plane.height as f64 * f).round() as u32,
        )
    }
}

/// A decoder failure only drops the frame; cancelling and failures to write
/// the cache end the build.
enum Outcome {
    Frame(Cached),
    Failed(String),
}

fn decode_to_files(
    dir: &Path,
    k: usize,
    source: &dyn FrameSource,
    colour: bool,
) -> Result<Outcome> {
    let began = std::time::Instant::now();
    let image = match source.decode(false) {
        Ok(image) => image,
        Err(Error::Cancelled) => return Err(Error::Cancelled),
        Err(e) => return Ok(Outcome::Failed(e.to_string())),
    };
    DECODE_NS.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
    let began = std::time::Instant::now();
    let size = image.size();
    let path = if colour {
        let path = dir.join(format!("{k}.rgb"));
        write_raw(&path, size, &image.data)?;
        path
    } else {
        let path = dir.join(format!("{k}.luma"));
        let lum: Vec<u16> = image
            .data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                let y = Rgb16::luma([
                    Rgb16::unit_from_code(p[0]),
                    Rgb16::unit_from_code(p[1]),
                    Rgb16::unit_from_code(p[2]),
                ]);
                (y * 65535.0).round().clamp(0.0, 65535.0) as u16
            })
            .collect();
        write_raw(&path, size, &lum)?;
        path
    };
    drop(image);
    WRITE_NS.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
    Ok(Outcome::Frame(Cached {
        size,
        data: map(&path)?,
    }))
}

impl FrameCache {
    /// Drop every mapping, then hand the directory to `remove` together with the number of mappings
    /// still alive (always 0: Windows cannot delete a file that is still mapped).
    fn teardown(&mut self, remove: impl FnOnce(&Path, usize)) {
        self.frames.clear();
        remove(&self.dir, self.frames.len());
    }
}

impl Drop for FrameCache {
    fn drop(&mut self) {
        self.teardown(|dir, _| {
            let _ = std::fs::remove_dir_all(dir);
        });
    }
}

/// The frames of a cache in the reference geometry, cropped to `crop`: the
/// fusion input. With a colour cache nothing is decoded and strips are
/// resampled from the mapping. With a luminance-only cache, depth passes read
/// luminance from the mapping and colour is decoded again, frame by frame,
/// when a pass asks for it (`open_colour`), up to two frames ahead.
pub struct CachedFrames {
    cache: Arc<FrameCache>,
    /// Cache index of each fused frame.
    members: Vec<usize>,
    transforms: Vec<Transform>,
    crop: Rect,
    /// Colour decodes under way or done, by fused frame index.
    ahead: Mutex<HashMap<usize, std::thread::JoinHandle<Result<Rgb16>>>>,
}

impl CachedFrames {
    /// `members[i]` is the cache frame fused as frame `i`, seen through `transforms[i]`.
    pub fn new(
        cache: Arc<FrameCache>,
        members: Vec<usize>,
        transforms: Vec<Transform>,
        crop: Rect,
    ) -> Self {
        debug_assert_eq!(members.len(), transforms.len());
        Self {
            cache,
            members,
            transforms,
            crop,
            ahead: Mutex::new(HashMap::new()),
        }
    }

    pub fn size(&self) -> Size {
        Size {
            width: self.crop.width,
            height: self.crop.height,
        }
    }
}

/// Where a frame's colour samples come from.
#[derive(Clone)]
enum Colour {
    Cache(Arc<FrameCache>, usize),
    Decoded(Arc<Rgb16>),
    /// A luminance-only cache frame opened for a luminance pass.
    None,
}

type Pending = Option<(StripSpan, std::thread::JoinHandle<StripF32>)>;

struct CachedFrame {
    cache: Arc<FrameCache>,
    k: usize,
    colour: Colour,
    transform: Transform,
    crop: Rect,
    pending: Mutex<Pending>,
    /// Luminance computed from a colour cache, once per open frame.
    luma: OnceLock<Vec<u16>>,
}

fn resample_colour(colour: &Colour, t: &Transform, crop: Rect, span: StripSpan) -> StripF32 {
    match colour {
        Colour::Cache(cache, k) => {
            let s = cache.size(*k);
            cache.read_ahead(*k, span.load_y0, span.load_rows);
            let strip = resample_strip_view(
                s.width,
                s.height,
                cache.rgb(*k),
                t,
                crop,
                span.load_y0,
                span.load_rows,
            );
            // The rows the strip read are not needed again soon.
            cache.release_rows(*k, span.load_y0, span.load_rows);
            strip
        }
        Colour::Decoded(rgb) => resample_strip_view(
            rgb.width,
            rgb.height,
            &rgb.data,
            t,
            crop,
            span.load_y0,
            span.load_rows,
        ),
        Colour::None => unreachable!("a luminance pass asked for colour; use open_colour"),
    }
}

impl AlignedFrame for CachedFrame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        let began = std::time::Instant::now();
        let strip = self.strip_inner(span);
        crate::fusion::timing::add(crate::fusion::timing::Stage::Resample, began);
        strip
    }

    fn prefetch(&self, span: StripSpan) {
        let (colour, t, crop) = (self.colour.clone(), self.transform, self.crop);
        let handle = std::thread::spawn(move || resample_colour(&colour, &t, crop, span));
        if let Ok(mut p) = self.pending.lock() {
            *p = Some((span, handle));
        }
    }

    /// Resampled from the luminance plane (as stored, or computed once from
    /// colour), the same way for both kinds of cache.
    fn luma_strip(&self, span: StripSpan) -> StripF32 {
        let began = std::time::Instant::now();
        let s = self.cache.size(self.k);
        let strip = match self.cache.luma_view(self.k) {
            Some(plane) => {
                self.cache.read_ahead(self.k, span.load_y0, span.load_rows);
                let strip = resample_luma_view(
                    s.width,
                    s.height,
                    plane,
                    &self.transform,
                    self.crop,
                    span.load_y0,
                    span.load_rows,
                );
                self.cache
                    .release_rows(self.k, span.load_y0, span.load_rows);
                strip
            }
            None => {
                let plane = self.luma.get_or_init(|| self.cache.luma(self.k));
                resample_luma_view(
                    s.width,
                    s.height,
                    plane,
                    &self.transform,
                    self.crop,
                    span.load_y0,
                    span.load_rows,
                )
            }
        };
        crate::fusion::timing::add(crate::fusion::timing::Stage::Resample, began);
        strip
    }
}

impl CachedFrame {
    fn strip_inner(&self, span: StripSpan) -> StripF32 {
        let ready = self.pending.lock().ok().and_then(|mut p| match p.take() {
            Some((s, handle)) if s == span => Some(handle),
            _ => None,
        });
        if let Some(handle) = ready
            && let Ok(strip) = handle.join()
        {
            return strip;
        }
        resample_colour(&self.colour, &self.transform, self.crop, span)
    }
}

fn decode_again(source: &dyn FrameSource) -> Result<Rgb16> {
    source.decode(false).map_err(|e| match e {
        Error::Cancelled => Error::Cancelled,
        e => Error::Invalid(format!("{} cannot be decoded: {e}", source.name())),
    })
}

impl CachedFrames {
    fn frame(&self, i: usize, colour: Colour) -> Box<CachedFrame> {
        Box::new(CachedFrame {
            cache: self.cache.clone(),
            k: self.members[i],
            colour,
            transform: self.transforms[i],
            crop: self.crop,
            pending: Mutex::new(None),
            luma: OnceLock::new(),
        })
    }
}

impl AlignedFrames for CachedFrames {
    fn len(&self) -> usize {
        self.members.len()
    }

    fn open(&self, i: usize) -> Result<Box<dyn AlignedFrame>> {
        let k = self.members[i];
        let colour = if self.cache.has_colour() {
            Colour::Cache(self.cache.clone(), k)
        } else {
            Colour::None
        };
        Ok(self.frame(i, colour))
    }

    fn open_colour(&self, i: usize) -> Result<Box<dyn AlignedFrame>> {
        if self.cache.has_colour() {
            return self.open(i);
        }
        let waited = std::time::Instant::now();
        let handle = self.ahead.lock().ok().and_then(|mut a| a.remove(&i));
        let rgb = match handle {
            Some(h) => h
                .join()
                .map_err(|_| Error::Invalid("a decoding thread panicked".into()))??,
            None => {
                let source = self.cache.source(self.members[i]).expect("kept source");
                decode_again(&**source)?
            }
        };
        crate::fusion::timing::add(crate::fusion::timing::Stage::DecodeWait, waited);
        Ok(self.frame(i, Colour::Decoded(Arc::new(rgb))))
    }

    fn will_open(&self, i: usize) {
        if self.cache.has_colour() {
            return;
        }
        let Some(source) = self.cache.source(self.members[i]).cloned() else {
            return;
        };
        if let Ok(mut a) = self.ahead.lock()
            && !a.contains_key(&i)
        {
            a.insert(i, std::thread::spawn(move || decode_again(&*source)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::meta::{FileKind, FrameMeta, TimeSource};
    use crate::io::source::MemorySource;
    use crate::testkit::files;
    use std::sync::atomic::AtomicUsize;

    struct Counting {
        inner: MemorySource,
        full: AtomicUsize,
    }

    impl FrameSource for Counting {
        fn name(&self) -> &str {
            self.inner.name()
        }

        fn meta(&self) -> Result<FrameMeta> {
            self.inner.meta()
        }

        fn decode(&self, half_size: bool) -> Result<Rgb16> {
            if !half_size {
                self.full.fetch_add(1, Ordering::SeqCst);
            }
            self.inner.decode(half_size)
        }
    }

    fn textured(seed: u32, w: u32, h: u32) -> Rgb16 {
        let data = (0..w * h * 3)
            .map(|i| ((i ^ seed).wrapping_mul(2_654_435_761) >> 15) as u16)
            .collect();
        Rgb16::new(w, h, data).unwrap()
    }

    fn base(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("stacker-cache-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn counting(n: u32) -> (Vec<Arc<Counting>>, Vec<Arc<dyn FrameSource>>) {
        let counted: Vec<Arc<Counting>> = (0..n)
            .map(|i| {
                Arc::new(Counting {
                    inner: MemorySource {
                        name: format!("f{i}"),
                        meta: FrameMeta {
                            kind: FileKind::Raster,
                            capture_time: 0,
                            time_source: TimeSource::Exif,
                            camera: String::new(),
                            lens: String::new(),
                            focal_length_mm: 50.0,
                            width: 37,
                            height: 29,
                        },
                        image: Arc::new(textured(i + 1, 37, 29)),
                    },
                    full: AtomicUsize::new(0),
                })
            })
            .collect();
        let sources = counted
            .iter()
            .map(|c| c.clone() as Arc<dyn FrameSource>)
            .collect();
        (counted, sources)
    }

    #[test]
    fn cache_decodes_each_frame_once() {
        let base = base("once");
        let (counted, sources) = counting(6);
        let cache = FrameCache::build_in(&base, &sources, 3, &CancelToken::new()).unwrap();
        for _ in 0..2 {
            for k in 0..6 {
                let rows = cache.rgb_rows(k, 0, cache.size(k).height);
                assert_eq!(rows.len(), 37 * 29 * 3);
                assert_eq!(cache.luma(k).len(), 37 * 29);
            }
        }
        let decodes: Vec<usize> = counted
            .iter()
            .map(|c| c.full.load(Ordering::SeqCst))
            .collect();
        assert_eq!(decodes, vec![1; 6], "6 full decodes in all");
        drop(cache);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_rows_equal_direct_decode() {
        let base = base("rows");
        let (_, sources) = counting(3);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        for (k, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            assert_eq!(cache.rgb_rows(k, 0, direct.height), &direct.data[..]);
            // A window of rows.
            let row = direct.width as usize * 3;
            assert_eq!(cache.rgb_rows(k, 5, 7), &direct.data[5 * row..12 * row]);
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|p| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(p[0]),
                        Rgb16::unit_from_code(p[1]),
                        Rgb16::unit_from_code(p[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(k), want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_holds_rgb_only_and_luma_matches_direct() {
        let base = base("rgb_only");
        let (_, sources) = counting(3);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let names: Vec<String> = std::fs::read_dir(cache.dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|n| n.ends_with(".rgb")), "{names:?}");
        for (k, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|p| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(p[0]),
                        Rgb16::unit_from_code(p[1]),
                        Rgb16::unit_from_code(p[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(k), want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn direct_written_frame_reads_back_identically() {
        use crate::fusion::strips::{AlignedFrames, StripPlan};
        let base = base("direct");
        let (_, sources) = counting(2);
        let cache =
            Arc::new(FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap());
        for (k, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            // 37 x 29 x 6 bytes is not a multiple of 4096.
            assert_ne!(direct.data.len() * 2 % 4096, 0);
            assert_eq!(cache.rgb(k), &direct.data[..]);
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|p| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(p[0]),
                        Rgb16::unit_from_code(p[1]),
                        Rgb16::unit_from_code(p[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(k), want);
            // And through a strip of the fusion input.
            let crop = Rect {
                x: 0,
                y: 0,
                width: 37,
                height: 29,
            };
            let t = Transform::identity();
            let frames = CachedFrames::new(cache.clone(), vec![k], vec![t], crop);
            let span = StripPlan::new(16, 2, 4).strips(29).nth(1).unwrap();
            let got = frames.open(0).unwrap().strip(span);
            let want =
                resample_strip_view(37, 29, &direct.data, &t, crop, span.load_y0, span.load_rows);
            assert_eq!(got.data, want.data);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    fn sized(n: u32, w: u32, h: u32) -> (Vec<Arc<Counting>>, Vec<Arc<dyn FrameSource>>) {
        let counted: Vec<Arc<Counting>> = (0..n)
            .map(|i| {
                Arc::new(Counting {
                    inner: MemorySource {
                        name: format!("s{i}"),
                        meta: FrameMeta {
                            kind: FileKind::Raster,
                            capture_time: 0,
                            time_source: TimeSource::Exif,
                            camera: String::new(),
                            lens: String::new(),
                            focal_length_mm: 50.0,
                            width: w,
                            height: h,
                        },
                        image: Arc::new(textured(i + 1, w, h)),
                    },
                    full: AtomicUsize::new(0),
                })
            })
            .collect();
        let sources = counted
            .iter()
            .map(|c| c.clone() as Arc<dyn FrameSource>)
            .collect();
        (counted, sources)
    }

    fn whole(w: u32, h: u32) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        }
    }

    #[test]
    fn depth_map_cache_writes_no_colour() {
        let base = base("no_colour");
        let (_, sources) = sized(3, 61, 40);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let cache = built.cache;
        assert!(!cache.has_colour());
        let names: Vec<String> = std::fs::read_dir(cache.dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|n| n.ends_with(".luma")), "{names:?}");
        for (k, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|p| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(p[0]),
                        Rgb16::unit_from_code(p[1]),
                        Rgb16::unit_from_code(p[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(k), want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn on_demand_blend_equals_cached_blend() {
        use crate::fusion::dmap::DepthMap;
        use crate::fusion::strips::FusionMethod;
        let base = base("on_demand");
        let (w, h) = (96u32, 64u32);
        let (_, sources) = sized(4, w, h);
        let fuse = |colour: bool| {
            let built =
                FrameCache::build_with(&base, &sources, 2, colour, &CancelToken::new(), &|_| {})
                    .unwrap();
            let cache = Arc::new(built.cache);
            let frames = CachedFrames::new(
                cache,
                (0..4).collect(),
                vec![Transform::identity(); 4],
                whole(w, h),
            );
            DepthMap::default()
                .fuse(
                    &frames,
                    frames.size(),
                    &|_: Progress| {},
                    &CancelToken::new(),
                )
                .unwrap()
        };
        let cached = fuse(true);
        let on_demand = fuse(false);
        assert_eq!(on_demand.data, cached.data, "bit for bit");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn blend_decodes_only_reaching_frames() {
        use crate::fusion::dmap::accum::half_size;
        use crate::fusion::dmap::render::blend;
        let base = base("reaching");
        let (w, h) = (64u32, 48u32);
        let (counted, sources) = sized(3, w, h);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let frames = CachedFrames::new(
            Arc::new(built.cache),
            (0..3).collect(),
            vec![Transform::identity(); 3],
            whole(w, h),
        );
        // The depth map selects frame 0 everywhere: frames 1 and 2 reach no strip.
        let (hw, hh) = half_size(w, h);
        let depth = Plane::new(hw, hh, vec![0.0; (hw * hh) as usize]).unwrap();
        blend(
            &frames,
            Size {
                width: w,
                height: h,
            },
            &depth,
            1.0,
            16,
            0,
            3,
            &|_: Progress| {},
            &CancelToken::new(),
        )
        .unwrap();
        let decodes: Vec<usize> = counted
            .iter()
            .map(|c| c.full.load(Ordering::SeqCst))
            .collect();
        assert_eq!(decodes, vec![2, 1, 1], "only frame 0 is decoded again");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn blend_holds_at_most_five_decoded_frames() {
        use crate::fusion::dmap::accum::half_size;
        use crate::fusion::dmap::render::blend;
        use crate::fusion::strips::AlignedFrames;
        // Delegates to the cache's frames and records how many colour decodes
        // are held (under way, done and waiting, or opened) at any moment.
        struct Spy {
            inner: CachedFrames,
            peak: AtomicUsize,
        }
        impl Spy {
            fn note(&self, current: usize) {
                let held = self.inner.ahead.lock().unwrap().len() + current;
                self.peak.fetch_max(held, Ordering::SeqCst);
            }
        }
        impl AlignedFrames for Spy {
            fn len(&self) -> usize {
                self.inner.len()
            }
            fn open(&self, i: usize) -> Result<Box<dyn AlignedFrame>> {
                self.inner.open(i)
            }
            fn open_colour(&self, i: usize) -> Result<Box<dyn AlignedFrame>> {
                self.note(0);
                let f = self.inner.open_colour(i);
                // The opened frame is held while the queue has refilled.
                self.note(1);
                f
            }
            fn will_open(&self, i: usize) {
                self.inner.will_open(i);
                self.note(0);
            }
        }
        let base = base("five");
        let (w, h, n) = (64u32, 48u32, 12u32);
        let (counted, sources) = sized(n, w, h);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let spy = Spy {
            inner: CachedFrames::new(
                Arc::new(built.cache),
                (0..n as usize).collect(),
                vec![Transform::identity(); n as usize],
                whole(w, h),
            ),
            peak: AtomicUsize::new(0),
        };
        // Depth ramps over all frames, so every frame reaches a strip.
        let (hw, hh) = half_size(w, h);
        let data = (0..hw * hh)
            .map(|i| (i % hw) as f32 * (n - 1) as f32 / (hw - 1) as f32)
            .collect();
        let depth = Plane::new(hw, hh, data).unwrap();
        blend(
            &spy,
            Size {
                width: w,
                height: h,
            },
            &depth,
            1.0,
            16,
            0,
            n as usize,
            &|_: Progress| {},
            &CancelToken::new(),
        )
        .unwrap();
        let peak = spy.peak.load(Ordering::SeqCst);
        assert!(
            (2..=5).contains(&peak),
            "held {peak} decoded frames at once"
        );
        let decodes: Vec<usize> = counted
            .iter()
            .map(|c| c.full.load(Ordering::SeqCst))
            .collect();
        assert_eq!(
            decodes,
            vec![2; n as usize],
            "each frame decoded again once"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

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

    #[test]
    fn alignment_reads_each_frame_luma_once() {
        use crate::align::align_cached;
        use crate::align::model::TransformMode;
        use crate::stack::settings::AlignParams;
        let base = base("luma_once");
        let (_, sources) = counting(9);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(cache.luma_computations(), 0);
        // The links may fail on this noise; what counts is how often the
        // planes were computed while they were tried.
        let _ = align_cached(
            &cache,
            TransformMode::Auto,
            &AlignParams::default(),
            &|_: Progress| {},
            &CancelToken::new(),
        );
        assert_eq!(cache.luma_computations(), 9, "one per frame");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "linux")]
    fn rss_file_kb() -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find_map(|l| l.strip_prefix("RssFile:"))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .unwrap()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn cache_releases_consumed_pages() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let base = base("release");
        // Light tests (the user ordered small data): 6 frames of 800 x 600
        // instead of 10 of 2000 x 1500. Unreleased pages would still grow
        // RssFile by 6 frames, three times the bound below.
        let (w, h) = (800u32, 600u32);
        let frame_kb = (w as u64 * h as u64 * 6) / 1024;
        let sources: Vec<Arc<dyn FrameSource>> = (0..6)
            .map(|i| {
                Arc::new(MemorySource {
                    name: format!("f{i}"),
                    meta: FrameMeta {
                        kind: FileKind::Raster,
                        capture_time: 0,
                        time_source: TimeSource::Exif,
                        camera: String::new(),
                        lens: String::new(),
                        focal_length_mm: 50.0,
                        width: w,
                        height: h,
                    },
                    image: Arc::new(textured(i + 1, w, h)),
                }) as Arc<dyn FrameSource>
            })
            .collect();
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let before = rss_file_kb();
        let mut sum = 0u64;
        for k in 0..cache.len() {
            // Touch every page, then let go of them, as the passes do.
            sum += cache
                .rgb(k)
                .iter()
                .step_by(1024)
                .map(|&v| v as u64)
                .sum::<u64>();
            cache.release(k);
            // Rows are released the same way.
            sum += cache.rgb_rows(k, 0, 100)[0] as u64;
            cache.release_rows(k, 0, 100);
        }
        assert!(sum > 0);
        let grown = rss_file_kb().saturating_sub(before);
        assert!(
            grown < 2 * frame_kb,
            "RssFile grew by {grown} kB over 6 frames of {frame_kb} kB"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_directory_is_removed_on_drop_and_cancel() {
        let base = base("drop");
        let (_, sources) = counting(4);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let dir = cache.dir().to_path_buf();
        assert!(dir.is_dir(), "the directory exists while the cache lives");
        assert!(std::fs::read_dir(&dir).unwrap().count() >= 4);
        drop(cache);
        assert!(!dir.exists(), "gone after drop");

        // Cancelled by the progress callback after the first frame.
        let token = CancelToken::new();
        let t = token.clone();
        let r = FrameCache::build_dropping_in(&base, &sources, 1, &token, &move |p: Progress| {
            if p.done >= 1 {
                t.cancel();
            }
        });
        assert!(matches!(r, Err(Error::Cancelled)));
        assert_eq!(
            std::fs::read_dir(&base).unwrap().count(),
            0,
            "a cancelled build leaves nothing"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn mappings_are_dropped_before_the_directory_is_removed() {
        let base = base("order");
        let (_, sources) = counting(3);
        let mut cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(cache.frames.len(), 3);
        let mut seen = None;
        cache.teardown(|dir, mapped| seen = Some((dir.is_dir(), mapped)));
        assert_eq!(
            seen,
            Some((true, 0)),
            "no mapping may be alive when removal starts"
        );
        drop(cache);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn failed_build_removes_the_run_directory() {
        struct Broken(FrameMeta);
        impl FrameSource for Broken {
            fn name(&self) -> &str {
                "broken"
            }
            fn meta(&self) -> Result<FrameMeta> {
                Ok(self.0.clone())
            }
            fn decode(&self, _: bool) -> Result<Rgb16> {
                Err(Error::Invalid("undecodable".into()))
            }
        }
        let base = base("failed");
        let (counted, mut sources) = counting(3);
        sources.push(Arc::new(Broken(counted[0].inner.meta().unwrap())));
        let r = FrameCache::build_in(&base, &sources, 2, &CancelToken::new());
        assert!(matches!(r, Err(Error::Invalid(m)) if m.contains("broken")));
        assert_eq!(
            std::fs::read_dir(&base).unwrap().count(),
            0,
            "a failed run leaves no directory"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_never_writes_next_to_sources() {
        let base = base("sources_cache");
        let src = base_named("sources");
        let paths: Vec<PathBuf> = (0..2)
            .map(|i| {
                let p = src.join(format!("f{i}.tif"));
                files::write_tiff(&p, &textured(i + 1, 40, 30), false, None).unwrap();
                p
            })
            .collect();
        let sources: Vec<Arc<dyn FrameSource>> = paths
            .iter()
            .map(|p| {
                Arc::new(crate::io::source::FileSource::new(p.clone())) as Arc<dyn FrameSource>
            })
            .collect();
        let list = |d: &Path| {
            let mut v: Vec<_> = std::fs::read_dir(d)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            v.sort();
            v
        };
        let before = list(&src);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(list(&src), before, "the source directory is untouched");
        assert!(cache.dir().starts_with(&base));
        drop(cache);
        assert_eq!(list(&src), before);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&src);
    }

    fn base_named(name: &str) -> PathBuf {
        base(name)
    }

    #[test]
    fn cache_base_follows_xdg_then_home() {
        assert_eq!(
            cache_base_from(Some("/x/cache"), Some("/home/u")).unwrap(),
            PathBuf::from("/x/cache/focus-stacker")
        );
        assert_eq!(
            cache_base_from(None, Some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.cache/focus-stacker")
        );
        assert_eq!(
            cache_base_from(Some(""), Some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.cache/focus-stacker")
        );
        assert!(cache_base_from(None, None).is_err());
    }
}
