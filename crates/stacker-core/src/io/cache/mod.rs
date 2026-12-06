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
use crate::image::{Plane, Rectangle, Rgb16, Size, StripF32};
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
    directory: PathBuf,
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
    /// The cache of the frames that decoded.
    pub cache: FrameCache,
    /// The source index of each cache frame, in cache order.
    pub kept: Vec<usize>,
    /// Source index and the decoder's message of each frame left out.
    pub dropped: Vec<(usize, String)>,
}

/// A counter that makes the cache folder of each build in this process unique.
static RUN: AtomicU64 = AtomicU64::new(0);
/// Makes the removal of stale cache folders run once per process.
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
            Some((frame_index, reason)) => Err(Error::Invalid(format!(
                "{} cannot be decoded: {reason}",
                sources[frame_index].name()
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

    /// [`FrameCache::build_dropping`] with the cache folder created under `base`.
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
        let directory = Self::create_run_directory(base)?;
        // From here on every exit removes the directory.
        let mut cache = FrameCache {
            directory,
            frames: Vec::new(),
            colour,
            sources: Vec::new(),
            luma_runs: AtomicUsize::new(0),
        };
        let results = DecodeWorkers::decode_all(
            &cache.directory,
            sources,
            threads,
            colour,
            cancel,
            progress,
        )?;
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
                .map_or(0, |elapsed| elapsed.as_nanos())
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
        for (frame_index, result) in results.into_iter().enumerate() {
            match result? {
                Outcome::Frame(frame) => {
                    kept.push(frame_index);
                    self.frames.push(frame);
                    if !self.colour {
                        self.sources.push(sources[frame_index].clone());
                    }
                }
                Outcome::Failed(reason) => dropped.push((frame_index, reason)),
            }
        }
        Ok((kept, dropped))
    }

    /// The folder that holds the files of this cache.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// The number of frames in the cache.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Whether the cache holds no frame.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// The size in pixels of the frame `frame_index`.
    pub fn size(&self, frame_index: usize) -> Size {
        self.frames[frame_index].size
    }

    /// Rows `y0 .. y0 + rows` of frame `frame_index`, interleaved RGB.
    pub fn rgb_rows(&self, frame_index: usize, y0: u32, rows: u32) -> &[u16] {
        assert!(self.colour, "a luminance-only cache holds no colour");
        let frame = &self.frames[frame_index];
        let row = frame.size.width as usize * 3;
        &frame.samples()[y0 as usize * row..(y0 + rows) as usize * row]
    }

    /// The whole frame as a view of the mapping.
    pub fn rgb(&self, frame_index: usize) -> &[u16] {
        assert!(self.colour, "a luminance-only cache holds no colour");
        self.frames[frame_index].samples()
    }

    /// Whether the cache holds colour (else luminance only).
    pub fn has_colour(&self) -> bool {
        self.colour
    }

    /// The source of cache frame `frame_index`, for a luminance-only cache.
    pub fn source(&self, frame_index: usize) -> Option<&Arc<dyn FrameSource>> {
        self.sources.get(frame_index)
    }

    /// The luminance plane of frame `frame_index` as stored (luminance-only cache).
    pub fn luma_view(&self, frame_index: usize) -> Option<&[u16]> {
        (!self.colour).then(|| self.frames[frame_index].samples())
    }

    /// BT.709 luminance of frame `frame_index`, one u16 per pixel, computed from the
    /// RGB rows; the frame's pages are released afterwards.
    pub fn luma(&self, frame_index: usize) -> Vec<u16> {
        self.luma_runs.fetch_add(1, Ordering::Relaxed);
        self.read_ahead(frame_index, 0, self.frames[frame_index].size.height);
        if !self.colour {
            let luma_samples = self.frames[frame_index].samples().to_vec();
            self.release(frame_index);
            return luma_samples;
        }
        let luma_samples: Vec<u16> = self
            .rgb(frame_index)
            .par_chunks(3 * 4096)
            .flat_map_iter(|chunk| {
                chunk.as_chunks::<3>().0.iter().map(|pixel| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ]);
                    (y * 65535.0).round().clamp(0.0, 65535.0) as u16
                })
            })
            .collect();
        self.release(frame_index);
        luma_samples
    }

    /// Luminance of frame `frame_index` as a float plane, 0..=1, full resolution.
    pub fn luma_plane(&self, frame_index: usize) -> Plane {
        let size = self.frames[frame_index].size;
        Plane {
            width: size.width,
            height: size.height,
            data: self
                .luma(frame_index)
                .into_iter()
                .map(Rgb16::unit_from_code)
                .collect(),
        }
    }

    /// How many luminance planes this cache has computed.
    pub fn luma_computations(&self) -> usize {
        self.luma_runs.load(Ordering::Relaxed)
    }

    /// Asks the kernel to read rows `y0 .. y0 + rows` of frame `frame_index` in ahead
    /// of use, in one large sequential request, instead of faulting the
    /// pages in one by one.
    pub fn read_ahead(&self, frame_index: usize, y0: u32, rows: u32) {
        let frame = &self.frames[frame_index];
        let row = self.row_bytes(frame_index);
        let start = (HEADER + y0 as usize * row) / 4096 * 4096;
        let end = (HEADER + (y0 + rows) as usize * row).min(frame.byte_count());
        // Page advice exists on Unix only; on Windows this does nothing.
        if end > start {
            frame.mapped_file().read_ahead(start, end - start);
        }
    }

    /// Bytes of one row of the stored frame.
    fn row_bytes(&self, frame_index: usize) -> usize {
        self.frames[frame_index].size.width as usize * if self.colour { 6 } else { 2 }
    }

    /// Tells the kernel the pages of frame `frame_index` are no longer needed; they are
    /// read from the file again if touched.
    pub fn release(&self, frame_index: usize) {
        let frame = &self.frames[frame_index];
        self.release_bytes(frame_index, 0, frame.byte_count());
    }

    /// [`FrameCache::release`] for rows `y0 .. y0 + rows` only.
    pub fn release_rows(&self, frame_index: usize, y0: u32, rows: u32) {
        let row = self.row_bytes(frame_index);
        self.release_bytes(frame_index, HEADER + y0 as usize * row, rows as usize * row);
    }

    /// Tells the system that the cached bytes of a frame, from `offset` for `length` bytes, are no
    /// longer needed; a no-op where the platform has no such call.
    #[cfg(not(unix))]
    fn release_bytes(&self, _k: usize, _offset: usize, _len: usize) {}

    /// Tells the system that the cached bytes of a frame, from `offset` for `length` bytes, are no
    /// longer needed; a no-op where the platform has no such call.
    #[cfg(unix)]
    fn release_bytes(&self, frame_index: usize, offset: usize, length: usize) {
        const PAGE: usize = 4096;
        let frame = &self.frames[frame_index];
        // Whole pages inside the range only.
        let start = offset.div_ceil(PAGE) * PAGE;
        let end = ((offset + length).min(frame.byte_count()) / PAGE) * PAGE;
        if end > start {
            frame.mapped_file().release(start, end - start);
        }
    }

    /// Luminance reduced (area-resampled) so its long side is `long_side`; the
    /// full plane when it is not longer.
    pub fn luma_reduced(&self, frame_index: usize, long_side: u32) -> Plane {
        let plane = self.luma_plane(frame_index);
        let long = plane.width.max(plane.height);
        if long <= long_side {
            return plane;
        }
        let factor = long_side as f64 / long as f64;
        plane.resize_area(
            (plane.width as f64 * factor).round() as u32,
            (plane.height as f64 * factor).round() as u32,
        )
    }
}

impl FrameCache {
    /// Drop every mapping, then hand the directory to `remove` together with the number of mappings
    /// still alive (always 0: Windows cannot delete a file that is still mapped).
    fn teardown(&mut self, remove: impl FnOnce(&Path, usize)) {
        self.frames.clear();
        remove(&self.directory, self.frames.len());
    }
}

impl Drop for FrameCache {
    fn drop(&mut self) {
        self.teardown(|directory, _| {
            let _ = std::fs::remove_dir_all(directory);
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
    crop: Rectangle,
    /// Colour decodes under way or done, by fused frame index.
    ahead: Mutex<HashMap<usize, std::thread::JoinHandle<Result<Rgb16>>>>,
}

impl CachedFrames {
    /// `members[i]` is the cache frame fused as frame `i`, seen through `transforms[i]`.
    pub fn new(
        cache: Arc<FrameCache>,
        members: Vec<usize>,
        transforms: Vec<Transform>,
        crop: Rectangle,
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

    /// The size of the aligned output: the crop rectangle.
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
    /// The colour is read from the cache file of this frame index.
    Cache(Arc<FrameCache>, usize),
    /// The colour comes from a frame decoded into memory.
    Decoded(Arc<Rgb16>),
    /// A luminance-only cache frame opened for a luminance pass.
    None,
}

impl Colour {
    /// The strip `span` of this frame's colour, resampled through `transform` into `crop`.
    fn resample(&self, transform: &Transform, crop: Rectangle, span: StripSpan) -> StripF32 {
        match self {
            Colour::Cache(cache, frame_index) => {
                let size = cache.size(*frame_index);
                cache.read_ahead(*frame_index, span.load_y0, span.load_rows);
                let strip = Resampler::strip_view(
                    size.width,
                    size.height,
                    cache.rgb(*frame_index),
                    transform,
                    crop,
                    span.load_y0,
                    span.load_rows,
                );
                // The rows the strip read are not needed again soon.
                cache.release_rows(*frame_index, span.load_y0, span.load_rows);
                strip
            }
            Colour::Decoded(rgb) => Resampler::strip_view(
                rgb.width,
                rgb.height,
                &rgb.data,
                transform,
                crop,
                span.load_y0,
                span.load_rows,
            ),
            Colour::None => unreachable!("a luminance pass asked for colour; use open_colour"),
        }
    }
}

/// The strip being read ahead on another thread: its span and the thread that returns it.
type Pending = Option<(StripSpan, std::thread::JoinHandle<StripF32>)>;

/// One group frame ready to be read in strips: its cache, colour source, transform to the reference
/// and the crop.
struct CachedFrame {
    cache: Arc<FrameCache>,
    frame_index: usize,
    colour: Colour,
    transform: Transform,
    crop: Rectangle,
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
        let (colour, transform, crop) = (self.colour.clone(), self.transform, self.crop);
        let handle = std::thread::spawn(move || colour.resample(&transform, crop, span));
        if let Ok(mut pending) = self.pending.lock() {
            *pending = Some((span, handle));
        }
    }

    /// Resampled from the luminance plane (as stored, or computed once from
    /// colour), the same way for both kinds of cache.
    fn luma_strip(&self, span: StripSpan) -> StripF32 {
        let began = std::time::Instant::now();
        let size = self.cache.size(self.frame_index);
        let strip = match self.cache.luma_view(self.frame_index) {
            Some(plane) => {
                self.cache
                    .read_ahead(self.frame_index, span.load_y0, span.load_rows);
                let strip = Resampler::luma_view(
                    size.width,
                    size.height,
                    plane,
                    &self.transform,
                    self.crop,
                    span.load_y0,
                    span.load_rows,
                );
                self.cache
                    .release_rows(self.frame_index, span.load_y0, span.load_rows);
                strip
            }
            None => {
                let plane = self.luma.get_or_init(|| self.cache.luma(self.frame_index));
                Resampler::luma_view(
                    size.width,
                    size.height,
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
    /// The strip `span` of this frame, taken from the read-ahead when it is the same span, or else
    /// resampled now.
    fn strip_inner(&self, span: StripSpan) -> StripF32 {
        let ready = self
            .pending
            .lock()
            .ok()
            .and_then(|mut pending| match pending.take() {
                Some((pending_span, handle)) if pending_span == span => Some(handle),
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
    /// The frame at member `index` of the group, reading its colour from `colour`.
    fn frame(&self, index: usize, colour: Colour) -> Box<CachedFrame> {
        Box::new(CachedFrame {
            cache: self.cache.clone(),
            frame_index: self.members[index],
            colour,
            transform: self.transforms[index],
            crop: self.crop,
            pending: Mutex::new(None),
            luma: OnceLock::new(),
        })
    }
}

impl AlignedFrames for CachedFrames {
    fn frame_count(&self) -> usize {
        self.members.len()
    }

    fn open(&self, index: usize) -> Result<Box<dyn AlignedFrame>> {
        let frame_index = self.members[index];
        let colour = if self.cache.has_colour() {
            Colour::Cache(self.cache.clone(), frame_index)
        } else {
            Colour::None
        };
        Ok(self.frame(index, colour))
    }

    fn open_colour(&self, index: usize) -> Result<Box<dyn AlignedFrame>> {
        if self.cache.has_colour() {
            return self.open(index);
        }
        let waited = std::time::Instant::now();
        let handle = self
            .ahead
            .lock()
            .ok()
            .and_then(|mut ahead| ahead.remove(&index));
        let rgb = match handle {
            Some(ready) => ready
                .join()
                .map_err(|_| Error::Invalid("a decoding thread panicked".into()))??,
            None => {
                let source = self.cache.source(self.members[index]).expect("kept source");
                DecodeWorkers::decode_again(&**source)?
            }
        };
        crate::fusion::timing::Stage::DecodeWait.record(waited);
        Ok(self.frame(index, Colour::Decoded(Arc::new(rgb))))
    }

    fn will_open(&self, index: usize) {
        if self.cache.has_colour() {
            return;
        }
        let Some(source) = self.cache.source(self.members[index]).cloned() else {
            return;
        };
        if let Ok(mut ahead) = self.ahead.lock()
            && !ahead.contains_key(&index)
        {
            ahead.insert(
                index,
                std::thread::spawn(move || DecodeWorkers::decode_again(&*source)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::metadata::{FileKind, FrameMetadata, TimeSource};
    use crate::io::source::MemorySource;
    use crate::testkit::files::TestFiles;
    use std::sync::atomic::AtomicUsize;

    /// A source that counts how many times it decodes a full-size frame.
    struct Counting {
        inner: MemorySource,
        full: AtomicUsize,
    }

    impl FrameSource for Counting {
        fn name(&self) -> &str {
            self.inner.name()
        }

        fn metadata(&self) -> Result<FrameMetadata> {
            self.inner.metadata()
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
        pub(in crate::io::cache) fn textured(seed: u32, width: u32, height: u32) -> Rgb16 {
            let data = (0..width * height * 3)
                .map(|index| ((index ^ seed).wrapping_mul(2_654_435_761) >> 15) as u16)
                .collect();
            Rgb16::new(width, height, data).unwrap()
        }

        /// A fresh, empty scratch folder for one test.
        pub(in crate::io::cache) fn base(name: &str) -> PathBuf {
            let directory = std::env::temp_dir()
                .join(format!("stacker-cache-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&directory);
            std::fs::create_dir_all(&directory).unwrap();
            directory
        }

        /// `count` counting sources of 37 x 29 pixels, as counted and as frame sources.
        fn counting(count: u32) -> (Vec<Arc<Counting>>, Vec<Arc<dyn FrameSource>>) {
            let counted: Vec<Arc<Counting>> = (0..count)
                .map(|index| {
                    Arc::new(Counting {
                        inner: MemorySource {
                            name: format!("f{i}", i = index),
                            metadata: FrameMetadata {
                                kind: FileKind::Raster,
                                capture_time: 0,
                                time_source: TimeSource::Exif,
                                camera: String::new(),
                                lens: String::new(),
                                focal_length_millimetres: 50.0,
                                width: 37,
                                height: 29,
                            },
                            image: Arc::new(CacheFixture::textured(index + 1, 37, 29)),
                        },
                        full: AtomicUsize::new(0),
                    })
                })
                .collect();
            let sources = counted
                .iter()
                .map(|frame_counter| frame_counter.clone() as Arc<dyn FrameSource>)
                .collect();
            (counted, sources)
        }

        /// `count` counting sources of `width` x `height` pixels, as counted and as frame sources.
        fn sized(
            count: u32,
            width: u32,
            height: u32,
        ) -> (Vec<Arc<Counting>>, Vec<Arc<dyn FrameSource>>) {
            let counted: Vec<Arc<Counting>> = (0..count)
                .map(|index| {
                    Arc::new(Counting {
                        inner: MemorySource {
                            name: format!("s{i}", i = index),
                            metadata: FrameMetadata {
                                kind: FileKind::Raster,
                                capture_time: 0,
                                time_source: TimeSource::Exif,
                                camera: String::new(),
                                lens: String::new(),
                                focal_length_millimetres: 50.0,
                                width,
                                height,
                            },
                            image: Arc::new(CacheFixture::textured(index + 1, width, height)),
                        },
                        full: AtomicUsize::new(0),
                    })
                })
                .collect();
            let sources = counted
                .iter()
                .map(|frame_counter| frame_counter.clone() as Arc<dyn FrameSource>)
                .collect();
            (counted, sources)
        }

        /// The rectangle covering a whole `width` x `height` frame.
        fn whole(width: u32, height: u32) -> Rectangle {
            Rectangle {
                x: 0,
                y: 0,
                width,
                height,
            }
        }

        /// The file-backed resident size of this process in kilobytes.
        fn rss_file_kb() -> u64 {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|line| line.strip_prefix("RssFile:"))
                .and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok())
                .unwrap()
        }
    }

    /// Building the cache decodes each frame once.
    #[test]
    fn cache_decodes_each_frame_once() {
        let base = CacheFixture::base("once");
        let (counted, sources) = CacheFixture::counting(6);
        let cache = FrameCache::build_in(&base, &sources, 3, &CancelToken::new()).unwrap();
        for _ in 0..2 {
            for frame_index in 0..6 {
                let rows = cache.rgb_rows(frame_index, 0, cache.size(frame_index).height);
                assert_eq!(rows.len(), 37 * 29 * 3);
                assert_eq!(cache.luma(frame_index).len(), 37 * 29);
            }
        }
        let decodes: Vec<usize> = counted
            .iter()
            .map(|counted_frame| counted_frame.full.load(Ordering::SeqCst))
            .collect();
        assert_eq!(decodes, vec![1; 6], "6 full decodes in all");
        drop(cache);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The rows read from the cache equal the rows of a direct decode.
    #[test]
    fn cache_rows_equal_direct_decode() {
        let base = CacheFixture::base("rows");
        let (_, sources) = CacheFixture::counting(3);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        for (frame_index, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            assert_eq!(
                cache.rgb_rows(frame_index, 0, direct.height),
                &direct.data[..]
            );
            // A window of rows.
            let row = direct.width as usize * 3;
            assert_eq!(
                cache.rgb_rows(frame_index, 5, 7),
                &direct.data[5 * row..12 * row]
            );
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|pixel| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(frame_index), want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The cache holds RGB only, and the luminance computed from it matches the direct computation.
    #[test]
    fn cache_holds_rgb_only_and_luma_matches_direct() {
        let base = CacheFixture::base("rgb_only");
        let (_, sources) = CacheFixture::counting(3);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let names: Vec<String> = std::fs::read_dir(cache.directory())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|name| name.ends_with(".rgb")), "{names:?}");
        for (frame_index, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|pixel| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(frame_index), want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A frame written with direct I/O reads back identically.
    #[test]
    fn direct_written_frame_reads_back_identically() {
        use crate::fusion::strips::{AlignedFrames, StripPlan};
        let base = CacheFixture::base("direct");
        let (_, sources) = CacheFixture::counting(2);
        let cache =
            Arc::new(FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap());
        for (frame_index, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            // 37 x 29 x 6 bytes is not a multiple of 4096.
            assert_ne!(direct.data.len() * 2 % 4096, 0);
            assert_eq!(cache.rgb(frame_index), &direct.data[..]);
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|pixel| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(frame_index), want);
            // And through a strip of the fusion input.
            let crop = Rectangle {
                x: 0,
                y: 0,
                width: 37,
                height: 29,
            };
            let transform = Transform::identity();
            let frames = CachedFrames::new(cache.clone(), vec![frame_index], vec![transform], crop);
            let span = StripPlan::new(16, 2, 4).strips(29).nth(1).unwrap();
            let got = frames.open(0).unwrap().strip(span);
            let want = Resampler::strip_view(
                37,
                29,
                &direct.data,
                &transform,
                crop,
                span.load_y0,
                span.load_rows,
            );
            assert_eq!(got.data, want.data);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A cache built for the depth map method writes luminance only.
    #[test]
    fn depth_map_cache_writes_no_colour() {
        let base = CacheFixture::base("no_colour");
        let (_, sources) = CacheFixture::sized(3, 61, 40);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let cache = built.cache;
        assert!(!cache.has_colour());
        let names: Vec<String> = std::fs::read_dir(cache.directory())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(
            names.iter().all(|name| name.ends_with(".luma")),
            "{names:?}"
        );
        for (frame_index, source) in sources.iter().enumerate() {
            let direct = source.decode(false).unwrap();
            let want: Vec<u16> = direct
                .data
                .chunks(3)
                .map(|pixel| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ]);
                    (y * 65535.0).round() as u16
                })
                .collect();
            assert_eq!(cache.luma(frame_index), want);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A blend that decodes colour on demand equals a blend from the cached colour.
    #[test]
    fn on_demand_blend_equals_cached_blend() {
        use crate::fusion::depth_map::DepthMap;
        use crate::fusion::strips::FusionMethod;
        let base = CacheFixture::base("on_demand");
        let (width, height) = (96u32, 64u32);
        let (_, sources) = CacheFixture::sized(4, width, height);
        let fuse = |colour: bool| {
            let built =
                FrameCache::build_with(&base, &sources, 2, colour, &CancelToken::new(), &|_| {})
                    .unwrap();
            let cache = Arc::new(built.cache);
            let frames = CachedFrames::new(
                cache,
                (0..4).collect(),
                vec![Transform::identity(); 4],
                CacheFixture::whole(width, height),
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

    /// A blend decodes only the frames that reach the strip.
    #[test]
    fn blend_decodes_only_reaching_frames() {
        use crate::fusion::depth_map::accumulator::DepthAccumulator;
        use crate::fusion::depth_map::render::DepthRenderer;
        let base = CacheFixture::base("reaching");
        let (width, height) = (64u32, 48u32);
        let (counted, sources) = CacheFixture::sized(3, width, height);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let frames = CachedFrames::new(
            Arc::new(built.cache),
            (0..3).collect(),
            vec![Transform::identity(); 3],
            CacheFixture::whole(width, height),
        );
        // The depth map selects frame 0 everywhere: frames 1 and 2 reach no strip.
        let (half_width, half_height) = DepthAccumulator::half_size(width, height);
        let depth = Plane::new(
            half_width,
            half_height,
            vec![0.0; (half_width * half_height) as usize],
        )
        .unwrap();
        DepthRenderer {
            frames: &frames,
            size: Size { width, height },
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
            .map(|counted_frame| counted_frame.full.load(Ordering::SeqCst))
            .collect();
        assert_eq!(decodes, vec![2, 1, 1], "only frame 0 is decoded again");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A blend holds at most five decoded frames at a time.
    #[test]
    fn blend_holds_at_most_five_decoded_frames() {
        use crate::fusion::depth_map::accumulator::DepthAccumulator;
        use crate::fusion::depth_map::render::DepthRenderer;
        use crate::fusion::strips::AlignedFrames;
        // Delegates to the cache's frames and records how many colour decodes
        // are held (under way, done and waiting, or opened) at any moment.
        struct Observer {
            inner: CachedFrames,
            peak: AtomicUsize,
        }
        impl Observer {
            fn note(&self, current: usize) {
                let held = self.inner.ahead.lock().unwrap().len() + current;
                self.peak.fetch_max(held, Ordering::SeqCst);
            }
        }
        impl AlignedFrames for Observer {
            fn frame_count(&self) -> usize {
                self.inner.frame_count()
            }
            fn open(&self, index: usize) -> Result<Box<dyn AlignedFrame>> {
                self.inner.open(index)
            }
            fn open_colour(&self, index: usize) -> Result<Box<dyn AlignedFrame>> {
                self.note(0);
                let result = self.inner.open_colour(index);
                // The opened frame is held while the queue has refilled.
                self.note(1);
                result
            }
            fn will_open(&self, index: usize) {
                self.inner.will_open(index);
                self.note(0);
            }
        }
        let base = CacheFixture::base("five");
        let (width, height, count) = (64u32, 48u32, 12u32);
        let (counted, sources) = CacheFixture::sized(count, width, height);
        let built = FrameCache::build_with(&base, &sources, 2, false, &CancelToken::new(), &|_| {})
            .unwrap();
        let observer = Observer {
            inner: CachedFrames::new(
                Arc::new(built.cache),
                (0..count as usize).collect(),
                vec![Transform::identity(); count as usize],
                CacheFixture::whole(width, height),
            ),
            peak: AtomicUsize::new(0),
        };
        // Depth ramps over all frames, so every frame reaches a strip.
        let (half_width, half_height) = DepthAccumulator::half_size(width, height);
        let data = (0..half_width * half_height)
            .map(|index| (index % half_width) as f32 * (count - 1) as f32 / (half_width - 1) as f32)
            .collect();
        let depth = Plane::new(half_width, half_height, data).unwrap();
        DepthRenderer {
            frames: &observer,
            size: Size { width, height },
            depth: &depth,
            transition_width: 1.0,
            strip_rows: 16,
            done_before: 0,
            total: count as usize,
            sink: &|_: Progress| {},
            cancel: &CancelToken::new(),
        }
        .blend()
        .unwrap();
        let peak = observer.peak.load(Ordering::SeqCst);
        assert!(
            (2..=5).contains(&peak),
            "held {peak} decoded frames at once"
        );
        let decodes: Vec<usize> = counted
            .iter()
            .map(|counted_frame| counted_frame.full.load(Ordering::SeqCst))
            .collect();
        assert_eq!(
            decodes,
            vec![2; count as usize],
            "each frame decoded again once"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Alignment reads the luminance of each frame once.
    #[test]
    fn alignment_reads_each_frame_luma_once() {
        use crate::align::StackAligner;
        use crate::align::model::TransformMode;
        use crate::stack::settings::AlignParameters;
        let base = CacheFixture::base("luma_once");
        let (_, sources) = CacheFixture::counting(9);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(cache.luma_computations(), 0);
        // The links may fail on this noise; what counts is how often the
        // planes were computed while they were tried.
        let _ = StackAligner::align_cached(
            &cache,
            TransformMode::Auto,
            &AlignParameters::default(),
            &|_: Progress| {},
            &CancelToken::new(),
        );
        assert_eq!(cache.luma_computations(), 9, "one per frame");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The cache releases the pages it has consumed.
    #[cfg(target_os = "linux")]
    #[cfg(target_os = "linux")]
    #[test]
    fn cache_releases_consumed_pages() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let base = CacheFixture::base("release");
        // Light tests (the user ordered small data): 6 frames of 800 x 600
        // instead of 10 of 2000 x 1500. Unreleased pages would still grow
        // RssFile by 6 frames, three times the bound below.
        let (width, height) = (800u32, 600u32);
        let frame_kb = (width as u64 * height as u64 * 6) / 1024;
        let sources: Vec<Arc<dyn FrameSource>> = (0..6)
            .map(|index| {
                Arc::new(MemorySource {
                    name: format!("f{i}", i = index),
                    metadata: FrameMetadata {
                        kind: FileKind::Raster,
                        capture_time: 0,
                        time_source: TimeSource::Exif,
                        camera: String::new(),
                        lens: String::new(),
                        focal_length_millimetres: 50.0,
                        width,
                        height,
                    },
                    image: Arc::new(CacheFixture::textured(index + 1, width, height)),
                }) as Arc<dyn FrameSource>
            })
            .collect();
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let before = CacheFixture::rss_file_kb();
        let mut sum = 0u64;
        for frame_index in 0..cache.frame_count() {
            // Touch every page, then let go of them, as the passes do.
            sum += cache
                .rgb(frame_index)
                .iter()
                .step_by(1024)
                .map(|&value| value as u64)
                .sum::<u64>();
            cache.release(frame_index);
            // Rows are released the same way.
            sum += cache.rgb_rows(frame_index, 0, 100)[0] as u64;
            cache.release_rows(frame_index, 0, 100);
        }
        assert!(sum > 0);
        let grown = CacheFixture::rss_file_kb().saturating_sub(before);
        assert!(
            grown < 2 * frame_kb,
            "RssFile grew by {grown} kB over 6 frames of {frame_kb} kB"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The cache folder is removed when the cache is dropped and when the build is cancelled.
    #[test]
    fn cache_directory_is_removed_on_drop_and_cancel() {
        let base = CacheFixture::base("drop");
        let (_, sources) = CacheFixture::counting(4);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        let directory = cache.directory().to_path_buf();
        assert!(
            directory.is_dir(),
            "the directory exists while the cache lives"
        );
        assert!(std::fs::read_dir(&directory).unwrap().count() >= 4);
        drop(cache);
        assert!(!directory.exists(), "gone after drop");

        // Cancelled by the progress callback after the first frame.
        let token = CancelToken::new();
        let cancel_token = token.clone();
        let result = FrameCache::build_dropping_in(
            &base,
            &sources,
            1,
            &token,
            &move |progress: Progress| {
                if progress.done >= 1 {
                    cancel_token.cancel();
                }
            },
        );
        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(
            std::fs::read_dir(&base).unwrap().count(),
            0,
            "a cancelled build leaves nothing"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The file mappings are dropped before the cache folder is removed.
    #[test]
    fn mappings_are_dropped_before_the_directory_is_removed() {
        let base = CacheFixture::base("order");
        let (_, sources) = CacheFixture::counting(3);
        let mut cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(cache.frames.len(), 3);
        let mut seen = None;
        cache.teardown(|directory, mapped| seen = Some((directory.is_dir(), mapped)));
        assert_eq!(
            seen,
            Some((true, 0)),
            "no mapping may be alive when removal starts"
        );
        drop(cache);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A build that fails removes its run folder.
    #[test]
    fn failed_build_removes_the_run_directory() {
        struct Broken(FrameMetadata);
        impl FrameSource for Broken {
            fn name(&self) -> &str {
                "broken"
            }
            fn metadata(&self) -> Result<FrameMetadata> {
                Ok(self.0.clone())
            }
            fn decode(&self, _: bool) -> Result<Rgb16> {
                Err(Error::Invalid("undecodable".into()))
            }
        }
        let base = CacheFixture::base("failed");
        let (counted, mut sources) = CacheFixture::counting(3);
        sources.push(Arc::new(Broken(counted[0].inner.metadata().unwrap())));
        let result = FrameCache::build_in(&base, &sources, 2, &CancelToken::new());
        assert!(matches!(result, Err(Error::Invalid(m)) if m.contains("broken")));
        assert_eq!(
            std::fs::read_dir(&base).unwrap().count(),
            0,
            "a failed run leaves no directory"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The cache is never written next to the source files.
    #[test]
    fn cache_never_writes_next_to_sources() {
        let base = CacheFixture::base("sources_cache");
        let source_directory = CacheFixture::base("sources");
        let paths: Vec<PathBuf> = (0..2)
            .map(|index| {
                let path = source_directory.join(format!("f{i}.tif", i = index));
                TestFiles::write_tiff(
                    &path,
                    &CacheFixture::textured(index + 1, 40, 30),
                    false,
                    None,
                )
                .unwrap();
                path
            })
            .collect();
        let sources: Vec<Arc<dyn FrameSource>> = paths
            .iter()
            .map(|path| {
                Arc::new(crate::io::source::FileSource::new(path.clone())) as Arc<dyn FrameSource>
            })
            .collect();
        let list = |directory: &Path| {
            let mut names: Vec<_> = std::fs::read_dir(directory)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            names.sort();
            names
        };
        let before = list(&source_directory);
        let cache = FrameCache::build_in(&base, &sources, 2, &CancelToken::new()).unwrap();
        assert_eq!(
            list(&source_directory),
            before,
            "the source directory is untouched"
        );
        assert!(cache.directory().starts_with(&base));
        drop(cache);
        assert_eq!(list(&source_directory), before);
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&source_directory);
    }
}
