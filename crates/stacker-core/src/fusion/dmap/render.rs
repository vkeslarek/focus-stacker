//! Pass B: blend the frames with tent weights around the regularised depth.

use super::accum::DepthAccumulator;
use crate::Result;
use crate::fusion::strips::{AlignedFrame, AlignedFrames, StripPlan};
use crate::image::{Plane, Rgb16, Size};
use crate::jobs::{CancelToken, EventSink, Progress};
use rayon::prelude::*;

/// The depth at full-resolution pixel `(x, y)`: bilinear in the half-resolution
/// plane, whose samples sit at the centres of 2 x 2 blocks.
pub fn depth_at(depth: &Plane, x: u32, y: u32) -> f32 {
    let (w, h) = (depth.width as usize, depth.height as usize);
    let fx = (x as f32 / 2.0 - 0.25).clamp(0.0, (w - 1) as f32);
    let fy = (y as f32 / 2.0 - 0.25).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let top = depth.data[y0 * w + x0] * (1.0 - tx) + depth.data[y0 * w + x1] * tx;
    let bottom = depth.data[y1 * w + x0] * (1.0 - tx) + depth.data[y1 * w + x1] * tx;
    top * (1.0 - ty) + bottom * ty
}

/// Tent weight of frame `k` at depth `d`; `t` is the transition width in
/// frames. Weights are computed in f64: they are cheap and cost the blend no
/// precision.
pub fn tent(d: f32, k: usize, t: f32) -> f64 {
    (1.0 - (d as f64 - k as f64).abs() / t as f64).max(0.0)
}

/// The weight of frame `k` at depth `d` as a share of all `n` frames' weights,
/// so the shares of a pixel add up to one.
fn share(d: f32, k: usize, n: usize, t: f32) -> f64 {
    let lo = ((d - t).floor().max(0.0)) as usize;
    let hi = (((d + t).ceil()) as usize).min(n - 1);
    let total: f64 = (lo..=hi).map(|j| tent(d, j, t)).sum();
    tent(d, k, t) / total
}

/// Adds `term` to the two-float sum `(hi, lo)` without losing the bits a plain
/// float32 addition drops (error-free transformation, float32 throughout).
fn add_compensated(hi: &mut f32, lo: &mut f32, term: f64) {
    let t_hi = term as f32;
    let t_lo = (term - t_hi as f64) as f32;
    let s = *hi + t_hi;
    let bb = s - *hi;
    let err = (*hi - (s - bb)) + (t_hi - bb);
    *hi = s;
    *lo += err + t_lo;
}

/// Whether frame `k` carries weight anywhere in the half-resolution rows
/// `lo..hi` (and their bilinear neighbours).
fn frame_reaches(depth: &Plane, rows: std::ops::Range<usize>, k: usize, t: f32) -> bool {
    let w = depth.width as usize;
    let (a, b) = (
        rows.start.saturating_sub(1),
        (rows.end + 1).min(depth.height as usize),
    );
    depth.data[a * w..b * w]
        .iter()
        .any(|&d| tent(d, k, t) > 0.0)
}

/// Frames whose colour decodes while the blend works on the current one.
pub const AHEAD: usize = 4;

/// Blends every frame into one image: output = sum of `w_k * frame_k` over the
/// sum of the weights, accumulated strip by strip in float32.
#[allow(clippy::too_many_arguments)]
pub fn blend(
    frames: &dyn AlignedFrames,
    size: Size,
    depth: &Plane,
    transition_width: f32,
    strip_rows: u32,
    done_before: usize,
    total: usize,
    sink: &dyn EventSink<Progress>,
    cancel: &CancelToken,
) -> Result<Rgb16> {
    let (w, h) = (size.width as usize, size.height as usize);
    debug_assert_eq!(
        (depth.width, depth.height),
        DepthAccumulator::half_size(size.width, size.height)
    );
    let t = transition_width.max(1.0);
    let plan = StripPlan::new(strip_rows, 2, 0);
    // Shares of the weights are normalised per pixel, so the sums are the
    // output; each is a pair of floats (value, rounding remainder).
    let mut acc = vec![0.0f32; w * h * 3];
    let mut rem = vec![0.0f32; w * h * 3];
    // The strips each frame reaches; a frame that reaches none is not opened.
    let reach: Vec<Vec<_>> = (0..frames.len())
        .map(|k| {
            plan.strips(size.height)
                .filter(|span| {
                    let rows = span.y0 as usize / 2..(span.y0 + span.rows).div_ceil(2) as usize;
                    frame_reaches(depth, rows, k, t)
                })
                .collect()
        })
        .collect();
    for k in 0..frames.len() {
        let mut frame: Option<Box<dyn AlignedFrame>> = None;
        let reaching = &reach[k];
        // Colour decoded on demand starts for this frame and the next `AHEAD`
        // that reach a strip: at most `AHEAD + 1` decoded frames are held.
        if !reaching.is_empty() {
            frames.will_open(k);
        }
        for j in (k + 1..frames.len())
            .filter(|&j| !reach[j].is_empty())
            .take(AHEAD)
        {
            frames.will_open(j);
        }
        for (i, &span) in reaching.iter().enumerate() {
            cancel.check()?;
            if frame.is_none() {
                frame = Some(frames.open_colour(k)?);
            }
            let opened = frame.as_ref().expect("opened");
            let strip = opened.strip(span);
            // The next strip resamples while this one is blended.
            if let Some(&next) = reaching.get(i + 1) {
                opened.prefetch(next);
            }
            let first = span.y0 as usize;
            let n = span.rows as usize;
            acc[first * w * 3..(first + n) * w * 3]
                .par_chunks_mut(w * 3)
                .zip(rem[first * w * 3..(first + n) * w * 3].par_chunks_mut(w * 3))
                .enumerate()
                .for_each(|(r, (arow, rrow))| {
                    let y = (first + r) as u32;
                    let src = &strip.data[(span.core_offset() as usize + r) * w * 3..][..w * 3];
                    for x in 0..w {
                        let d = depth_at(depth, x as u32, y);
                        if tent(d, k, t) > 0.0 {
                            let wt = share(d, k, frames.len(), t);
                            for c in 0..3 {
                                let i = x * 3 + c;
                                add_compensated(&mut arow[i], &mut rrow[i], wt * src[i] as f64);
                            }
                        }
                    }
                });
        }
        sink.send(Progress::new(done_before + k + 1, total));
    }
    let data = acc
        .par_iter()
        .zip(&rem)
        .map(|(&v, &r)| {
            ((v as f64 + r as f64) * 65535.0)
                .round()
                .clamp(0.0, 65535.0) as u16
        })
        .collect();
    Rgb16::new(size.width, size.height, data)
}
