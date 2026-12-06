//! The frame cache: every frame of a group is decoded once into a raw file
//! (interleaved RGB u16) under `$XDG_CACHE_HOME/focus-stacker/<run>/`, and
//! read back through `mmap` (design.md "Frame cache"). Luminance is computed
//! from the RGB rows where it is needed. Alignment, outlier detection and
//! fusion read the cache and never decode. Files are written with direct I/O,
//! so they never fill the page cache, and consumed ranges are released with
//! `madvise(DONTNEED)`, so the resident size stays near the working set.

mod decode;
mod frame_file;
mod location;

use crate::align::model::Transform;
use crate::align::resample::Resampler;
use crate::fusion::strips::{AlignedFrame, AlignedFrames, StripSpan};
use crate::image::{Plane, Rect, Rgb16, Size, StripF32};
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, Progress};
use crate::{Error, Result};
use decode::Outcome;
use frame_file::{FrameFile, HEADER};
use location::STALE_AFTER;
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::SystemTime;

pub use decode::{COLOUR_DECODE_THREADS, DECODE_THREADS, DecodeWorkers};
pub use location::CacheLocation;

/// The decoded frames of one group, on disk and mapped. The directory is
/// removed when the cache is dropped.
pub struct FrameCache {
    dir: PathBuf,
    frames: Vec<FrameFile>,
    /// Whether the files hold RGB (else luminance only; colour is decoded again
    /// from `sources` when a fusion needs it).
    colour: bool,
    /// The source of each cache frame, kept for a luminance-only cache.
    sources: Vec<Arc<dyn FrameSource>>,
    /// How many luminance planes were computed (for tests and diagnostics).
    luma_runs: AtomicUsize,
}

/// The source index and the decoder's message of each frame left out of a cache.
type DroppedFrames = Vec<(usize, String)>;

/// What building a cache found: the cache holds the frames that decoded, in
/// order; `kept[i]` is the source index of cache frame `i`.
pub struct Built {
    pub cache: FrameCache,
    pub kept: Vec<usize>,
    /// Source index and the decoder's message of each frame left out.
    pub dropped: Vec<(usize, String)>,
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
        let base = CacheLocation::base()?;
        CLEANED.call_once(|| CacheLocation::clean_stale(&base, STALE_AFTER));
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
        let base = CacheLocation::base()?;
        CLEANED.call_once(|| CacheLocation::clean_stale(&base, STALE_AFTER));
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
        let base = CacheLocation::base()?;
        CLEANED.call_once(|| CacheLocation::clean_stale(&base, STALE_AFTER));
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
        let dir = Self::create_run_directory(base)?;
        // From here on every exit removes the directory.
        let mut cache = FrameCache {
            dir,
            frames: Vec::new(),
            colour,
            sources: Vec::new(),
            luma_runs: AtomicUsize::new(0),
        };
        let results =
            DecodeWorkers::decode_all(&cache.dir, sources, threads, colour, cancel, progress)?;
        let (kept, dropped) = cache.take_outcomes(results, sources)?;
        cancel.check()?;
        Ok(Built {
            cache,
            kept,
            dropped,
        })
    }

    /// A new, empty run directory under `base`, named by process, run and time.
    fn create_run_directory(base: &Path) -> Result<PathBuf> {
        let run = format!(
            "run-{}-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        );
        let directory = base.join(run);
        std::fs::create_dir_all(&directory)?;
        Ok(directory)
    }

    /// Adds the frames that decoded to the cache. It returns the source index of each kept frame
    /// and the index and message of each frame left out, and fails on the first write error.
    fn take_outcomes(
        &mut self,
        results: Vec<Result<Outcome>>,
        sources: &[Arc<dyn FrameSource>],
    ) -> Result<(Vec<usize>, DroppedFrames)> {
        let (mut kept, mut dropped) = (Vec::new(), Vec::new());
        for (k, r) in results.into_iter().enumerate() {
            match r? {
                Outcome::Frame(frame) => {
                    kept.push(k);
                    self.frames.push(frame);
                    if !self.colour {
                        self.sources.push(sources[k].clone());
                    }
                }
                Outcome::Failed(reason) => dropped.push((k, reason)),
            }
        }
        Ok((kept, dropped))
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
        &f.samples()[y0 as usize * row..(y0 + rows) as usize * row]
    }

    /// The whole frame as a view of the mapping.
    pub fn rgb(&self, k: usize) -> &[u16] {
        assert!(self.colour, "a luminance-only cache holds no colour");
        self.frames[k].samples()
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
        (!self.colour).then(|| self.frames[k].samples())
    }

    /// BT.709 luminance of frame `k`, one u16 per pixel, computed from the
    /// RGB rows; the frame's pages are released afterwards.
    pub fn luma(&self, k: usize) -> Vec<u16> {
        self.luma_runs.fetch_add(1, Ordering::Relaxed);
        self.read_ahead(k, 0, self.frames[k].size.height);
        if !self.colour {
            let lum = self.frames[k].samples().to_vec();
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
        let end = (HEADER + (y0 + rows) as usize * row).min(f.byte_count());
        // Page advice exists on Unix only; on Windows this does nothing.
        if end > start {
            f.mapped_file().read_ahead(start, end - start);
        }
    }

    /// Bytes of one row of the stored frame.
    fn row_bytes(&self, k: usize) -> usize {
        self.frames[k].size.width as usize * if self.colour { 6 } else { 2 }
    }

    /// Tells the kernel the pages of frame `k` are no longer needed; they are
    /// read from the file again if touched.
    pub fn release(&self, k: usize) {
        let m = &self.frames[k];
        self.release_bytes(k, 0, m.byte_count());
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
        let m = &self.frames[k];
        // Whole pages inside the range only.
        let start = offset.div_ceil(PAGE) * PAGE;
        let end = ((offset + len).min(m.byte_count()) / PAGE) * PAGE;
        if end > start {
            m.mapped_file().release(start, end - start);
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

impl Colour {
    /// The strip `span` of this frame's colour, resampled through `t` into `crop`.
    fn resample(&self, t: &Transform, crop: Rect, span: StripSpan) -> StripF32 {
        match self {
            Colour::Cache(cache, k) => {
                let s = cache.size(*k);
                cache.read_ahead(*k, span.load_y0, span.load_rows);
                let strip = Resampler::strip_view(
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
            Colour::Decoded(rgb) => Resampler::strip_view(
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

impl AlignedFrame for CachedFrame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        let began = std::time::Instant::now();
        let strip = self.strip_inner(span);
        crate::fusion::timing::Stage::Resample.record(began);
        strip
    }

    fn prefetch(&self, span: StripSpan) {
        let (colour, t, crop) = (self.colour.clone(), self.transform, self.crop);
        let handle = std::thread::spawn(move || colour.resample(&t, crop, span));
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
                let strip = Resampler::luma_view(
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
                Resampler::luma_view(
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
        crate::fusion::timing::Stage::Resample.record(began);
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
        self.colour.resample(&self.transform, self.crop, span)
    }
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
                DecodeWorkers::decode_again(&**source)?
            }
        };
        crate::fusion::timing::Stage::DecodeWait.record(waited);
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
            a.insert(
                i,
                std::thread::spawn(move || DecodeWorkers::decode_again(&*source)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::meta::{FileKind, FrameMeta, TimeSource};
    use crate::io::source::MemorySource;
    use crate::testkit::files::TestFiles;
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

    /// Builders for the frame cache tests: sources, frames and scratch folders.
    pub(in crate::io::cache) struct CacheFixture;

    impl CacheFixture {
        /// A frame of deterministic pseudo-random samples.
        pub(in crate::io::cache) fn textured(seed: u32, w: u32, h: u32) -> Rgb16 {
            let data = (0..w * h * 3)
                .map(|i| ((i ^ seed).wrapping_mul(2_654_435_761) >> 15) as u16)
                .collect();
            Rgb16::new(w, h, data).unwrap()
        }

        /// A fresh, empty scratch folder for one test.
        pub(in crate::io::cache) fn base(name: &str) -> PathBuf {
            let dir = std::env::temp_dir()
                .join(format!("stacker-cache-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        }

        /// `n` counting sources of 37 x 29 pixels, as counted and as frame sources.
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
                            image: Arc::new(CacheFixture::textured(i + 1, 37, 29)),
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

        /// `n` counting sources of `w` x `h` pixels, as counted and as frame sources.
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
                            image: Arc::new(CacheFixture::textured(i + 1, w, h)),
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

        /// The rectangle covering a whole `w` x `h` frame.
        fn whole(w: u32, h: u32) -> Rect {
            Rect {
                x: 0,
                y: 0,
                width: w,
                height: h,
            }
        }

        /// The file-backed resident size of this process in kilobytes.
        fn rss_file_kb() -> u64 {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("RssFile:"))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
                .unwrap()
        }
    }

    #[test]
    fn cache_decodes_each_frame_once() {
        let base = CacheFixture::base("once");
        let (counted, sources) = CacheFixture::counting(6);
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
        let base = CacheFixture::base("rows");
        let (_, sources) = CacheFixture::counting(3);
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
        let base = CacheFixture::base("rgb_only");
        let (_, sources) = CacheFixture::counting(3);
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
        let base = CacheFixture::base("direct");
        let (_, sources) = CacheFixture::counting(2);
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
                Resampler::strip_view(37, 29, &direct.data, &t, crop, span.load_y0, span.load_rows);
            assert_eq!(got.data, want.data);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn depth_map_cache_writes_no_colour() {
        let base = CacheFixture::base("no_colour");
        let (_, sources) = CacheFixture::sized(3, 61, 40);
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
        let base = CacheFixture::base("on_demand");
        let (w, h) = (96u32, 64u32);
        let (_, sources) = CacheFixture::sized(4, w, h);
        let fuse = |colour: bool| {
            let built =
                FrameCache::build_with(&base, &sources, 2, colour, &CancelToken::new(), &|_| {})
                    .unwrap();
            let cache = Arc::new(built.cache);
            let frames = CachedFrames::new(
                cache,
                (0..4).collect(),
                vec![Transform::identity(); 4],
                CacheFixture::whole(w, h),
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
        use crate::fusion::dmap::accum::DepthAccumulator;
        use crate::fusion::dmap::render::DepthRenderer;
        let base = CacheFixture::base("reaching");
        let (w, h) = (64u32, 48u32);
        let (counted, sources) = CacheFixture::sized(3, w, h);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let frames = CachedFrames::new(
            Arc::new(built.cache),
            (0..3).collect(),
            vec![Transform::identity(); 3],
            CacheFixture::whole(w, h),
        );
        // The depth map selects frame 0 everywhere: frames 1 and 2 reach no strip.
        let (hw, hh) = DepthAccumulator::half_size(w, h);
        let depth = Plane::new(hw, hh, vec![0.0; (hw * hh) as usize]).unwrap();
        DepthRenderer {
            frames: &frames,
            size: Size {
                width: w,
                height: h,
            },
            depth: &depth,
            transition_width: 1.0,
            strip_rows: 16,
            done_before: 0,
            total: 3,
            sink: &|_: Progress| {},
            cancel: &CancelToken::new(),
        }
        .blend()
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
        use crate::fusion::dmap::accum::DepthAccumulator;
        use crate::fusion::dmap::render::DepthRenderer;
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
        let base = CacheFixture::base("five");
        let (w, h, n) = (64u32, 48u32, 12u32);
        let (counted, sources) = CacheFixture::sized(n, w, h);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let spy = Spy {
            inner: CachedFrames::new(
                Arc::new(built.cache),
                (0..n as usize).collect(),
                vec![Transform::identity(); n as usize],
                CacheFixture::whole(w, h),
            ),
            peak: AtomicUsize::new(0),
        };
        // Depth ramps over all frames, so every frame reaches a strip.
        let (hw, hh) = DepthAccumulator::half_size(w, h);
        let data = (0..hw * hh)
            .map(|i| (i % hw) as f32 * (n - 1) as f32 / (hw - 1) as f32)
            .collect();
        let depth = Plane::new(hw, hh, data).unwrap();
        DepthRenderer {
            frames: &spy,
            size: Size {
                width: w,
                height: h,
            },
            depth: &depth,
            transition_width: 1.0,
            strip_rows: 16,
            done_before: 0,
            total: n as usize,
            sink: &|_: Progress| {},
            cancel: &CancelToken::new(),
        }
        .blend()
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
    fn alignment_reads_each_frame_luma_once() {
        use crate::align::StackAligner;
        use crate::align::model::TransformMode;
        use crate::stack::settings::AlignParams;
        let base = CacheFixture::base("luma_once");
        let (_, sources) = CacheFixture::counting(9);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(cache.luma_computations(), 0);
        // The links may fail on this noise; what counts is how often the
        // planes were computed while they were tried.
        let _ = StackAligner::align_cached(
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
    #[cfg(target_os = "linux")]
    #[test]
    fn cache_releases_consumed_pages() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let base = CacheFixture::base("release");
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
                    image: Arc::new(CacheFixture::textured(i + 1, w, h)),
                }) as Arc<dyn FrameSource>
            })
            .collect();
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let before = CacheFixture::rss_file_kb();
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
        let grown = CacheFixture::rss_file_kb().saturating_sub(before);
        assert!(
            grown < 2 * frame_kb,
            "RssFile grew by {grown} kB over 6 frames of {frame_kb} kB"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_directory_is_removed_on_drop_and_cancel() {
        let base = CacheFixture::base("drop");
        let (_, sources) = CacheFixture::counting(4);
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
        let base = CacheFixture::base("order");
        let (_, sources) = CacheFixture::counting(3);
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
        let base = CacheFixture::base("failed");
        let (counted, mut sources) = CacheFixture::counting(3);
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
        let base = CacheFixture::base("sources_cache");
        let src = CacheFixture::base("sources");
        let paths: Vec<PathBuf> = (0..2)
            .map(|i| {
                let p = src.join(format!("f{i}.tif"));
                TestFiles::write_tiff(&p, &CacheFixture::textured(i + 1, 40, 30), false, None)
                    .unwrap();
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
}
