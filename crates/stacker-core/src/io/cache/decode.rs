//! Decoding the frames of a group into cache files, on worker threads.

use super::Cached;
use super::frame_file::{map, write_raw};
use crate::image::Rgb16;
use crate::io::source::FrameSource;
use crate::{Error, Result};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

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

static DECODE_NS: AtomicU64 = AtomicU64::new(0);
static WRITE_NS: AtomicU64 = AtomicU64::new(0);

/// Seconds spent decoding and writing the cache files since the last call,
/// summed over the decode threads (so it can exceed the wall time).
pub fn take_build_times() -> (f64, f64) {
    let secs = |a: &AtomicU64| Duration::from_nanos(a.swap(0, Ordering::Relaxed)).as_secs_f64();
    (secs(&DECODE_NS), secs(&WRITE_NS))
}

/// A decoder failure only drops the frame; cancelling and failures to write
/// the cache end the build.
pub(super) enum Outcome {
    Frame(Cached),
    Failed(String),
}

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

pub(super) fn decode_again(source: &dyn FrameSource) -> Result<Rgb16> {
    source.decode(false).map_err(|e| match e {
        Error::Cancelled => Error::Cancelled,
        e => Error::Invalid(format!("{} cannot be decoded: {e}", source.name())),
    })
}
