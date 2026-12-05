//! Decoding the frames of a group into cache files, on worker threads.

use super::frame_file::FrameFile;
use crate::image::Rgb16;
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, Progress};
use crate::{Error, Result};
use rayon::prelude::*;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Frames decoded at the same time unless the caller says otherwise
/// (LibRaw is single-threaded per image).
pub const DECODE_THREADS: usize = 4;

/// Frames decoded at the same time when the cache keeps colour: each worker
/// then also holds a full RGB frame, so one fewer keeps the 5 GB bound.
pub const COLOUR_DECODE_THREADS: usize = 3;

static DECODE_NS: AtomicU64 = AtomicU64::new(0);
static WRITE_NS: AtomicU64 = AtomicU64::new(0);

/// A decoder failure only drops the frame; cancelling and failures to write
/// the cache end the build.
pub(super) enum Outcome {
    Frame(FrameFile),
    Failed(String),
}

/// The decode workers of a cache build: how many run at a time, what they time and the decoding
/// of one frame into its cache file.
pub struct DecodeWorkers;

impl DecodeWorkers {
    /// The decode workers for a cache that keeps colour or luminance only.
    pub fn threads(colour: bool) -> usize {
        if colour {
            COLOUR_DECODE_THREADS
        } else {
            DECODE_THREADS
        }
    }

    /// Seconds spent decoding and writing the cache files since the last call,
    /// summed over the decode threads (so it can exceed the wall time).
    pub fn take_build_times() -> (f64, f64) {
        let secs = |a: &AtomicU64| Duration::from_nanos(a.swap(0, Ordering::Relaxed)).as_secs_f64();
        (secs(&DECODE_NS), secs(&WRITE_NS))
    }

    /// Decodes every source into a file under `dir`, `threads` at a time. `progress` hears of
    /// every frame handled; a cancelled build ends with the first `Cancelled`.
    pub(super) fn decode_all(
        dir: &Path,
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        colour: bool,
        cancel: &CancelToken,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Vec<Result<Outcome>>> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()
            .map_err(|e| Error::Invalid(format!("cannot start the decoding threads: {e}")))?;
        let done = Mutex::new(0usize);
        let n = sources.len();
        Ok(pool.install(|| {
            (0..n)
                .into_par_iter()
                .map(|k| {
                    cancel.check()?;
                    let r = Self::decode_to_files(dir, k, &*sources[k], colour);
                    if let Ok(mut d) = done.lock() {
                        *d += 1;
                        progress(Progress::new(*d, n));
                    }
                    r
                })
                .collect()
        }))
    }

    /// Decodes frame `k` from `source` into a cache file under `dir`, with or without colour.
    pub(super) fn decode_to_files(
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
            FrameFile::write(&path, size, &image.data)?;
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
            FrameFile::write(&path, size, &lum)?;
            path
        };
        drop(image);
        WRITE_NS.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
        Ok(Outcome::Frame(FrameFile::open(&path, size)?))
    }

    /// Decodes `source` again, for a luminance-only cache whose fusion wants colour.
    pub(super) fn decode_again(source: &dyn FrameSource) -> Result<Rgb16> {
        source.decode(false).map_err(|e| match e {
            Error::Cancelled => Error::Cancelled,
            e => Error::Invalid(format!("{} cannot be decoded: {e}", source.name())),
        })
    }
}
