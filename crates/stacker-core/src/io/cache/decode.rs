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

/// Total time spent decoding frames, in nanoseconds.
static DECODE_NANOSECONDS: AtomicU64 = AtomicU64::new(0);
/// Total time spent writing decoded frames to the cache, in nanoseconds.
static WRITE_NANOSECONDS: AtomicU64 = AtomicU64::new(0);

/// A decoder failure only drops the frame; cancelling and failures to write
/// the cache end the build.
pub(super) enum Outcome {
    /// The frame decoded and was written to its cache file.
    Frame(FrameFile),
    /// The decoder failed on the frame; the message is the decoder's.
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
        let seconds = |counter: &AtomicU64| {
            Duration::from_nanos(counter.swap(0, Ordering::Relaxed)).as_secs_f64()
        };
        (seconds(&DECODE_NANOSECONDS), seconds(&WRITE_NANOSECONDS))
    }

    /// Decodes every source into a file under `directory`, `threads` at a time. `progress` hears of
    /// every frame handled; a cancelled build ends with the first `Cancelled`.
    pub(super) fn decode_all(
        directory: &Path,
        sources: &[Arc<dyn FrameSource>],
        threads: usize,
        colour: bool,
        cancel: &CancelToken,
        progress: &(dyn Fn(Progress) + Sync),
    ) -> Result<Vec<Result<Outcome>>> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()
            .map_err(|error| {
                Error::Invalid(format!("cannot start the decoding threads: {e}", e = error))
            })?;
        let done = Mutex::new(0usize);
        let total = sources.len();
        Ok(pool.install(|| {
            (0..total)
                .into_par_iter()
                .map(|frame_index| {
                    cancel.check()?;
                    let result = Self::decode_to_files(
                        directory,
                        frame_index,
                        &*sources[frame_index],
                        colour,
                    );
                    if let Ok(mut done_count) = done.lock() {
                        *done_count += 1;
                        progress(Progress::new(*done_count, total));
                    }
                    result
                })
                .collect()
        }))
    }

    /// Decodes frame `frame_index` from `source` into a cache file under `directory`, with or
    /// without colour.
    pub(super) fn decode_to_files(
        directory: &Path,
        frame_index: usize,
        source: &dyn FrameSource,
        colour: bool,
    ) -> Result<Outcome> {
        let began = std::time::Instant::now();
        let image = match source.decode(false) {
            Ok(image) => image,
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(error) => return Ok(Outcome::Failed(error.to_string())),
        };
        DECODE_NANOSECONDS.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
        let began = std::time::Instant::now();
        let size = image.size();
        let path = if colour {
            let path = directory.join(format!("{k}.rgb", k = frame_index));
            FrameFile::write(&path, size, &image.data)?;
            path
        } else {
            let path = directory.join(format!("{k}.luma", k = frame_index));
            let luma: Vec<u16> = image
                .data
                .as_chunks::<3>()
                .0
                .iter()
                .map(|pixel| {
                    let y = Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ]);
                    (y * 65535.0).round().clamp(0.0, 65535.0) as u16
                })
                .collect();
            FrameFile::write(&path, size, &luma)?;
            path
        };
        drop(image);
        WRITE_NANOSECONDS.fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
        Ok(Outcome::Frame(FrameFile::open(&path, size)?))
    }

    /// Decodes `source` again, for a luminance-only cache whose fusion wants colour.
    pub(super) fn decode_again(source: &dyn FrameSource) -> Result<Rgb16> {
        source.decode(false).map_err(|error| match error {
            Error::Cancelled => Error::Cancelled,
            error => Error::Invalid(format!(
                "{} cannot be decoded: {e}",
                source.name(),
                e = error
            )),
        })
    }
}
