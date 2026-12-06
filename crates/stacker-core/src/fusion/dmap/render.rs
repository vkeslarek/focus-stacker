//! Pass B: blend the frames with tent weights around the regularised depth.

use super::accum::DepthAccumulator;
use crate::Result;
use crate::fusion::strips::{AlignedFrame, AlignedFrames, StripPlan, StripSpan};
use crate::image::{Plane, Rgb16, Size, StripF32};
use crate::jobs::{CancelToken, EventSink, Progress};
use rayon::prelude::*;

/// Frames whose colour decodes while the blend works on the current one.
pub const AHEAD: usize = 4;

/// What pass B blends: the frames, the regularised depth and how to walk them.
pub struct DepthRenderer<'a> {
    /// The aligned frames to blend.
    pub frames: &'a dyn AlignedFrames,
    /// The size of the output image.
    pub size: Size,
    /// The regularised depth of every 2 x 2 block, as a frame index with a fraction.
    pub depth: &'a Plane,
    /// Width of the blend between neighbouring frames, in frames.
    pub transition_width: f32,
    /// Rows per strip.
    pub strip_rows: u32,
    /// Frames the progress already counts, from the depth pass.
    pub done_before: usize,
    /// The total the progress counts to.
    pub total: usize,
    /// Where progress goes.
    pub sink: &'a dyn EventSink<Progress>,
    /// Checked between strips.
    pub cancel: &'a CancelToken,
}

/// The weighted colour sums of the blend: the value and the rounding remainder
/// of every sample (a two-float sum).
struct BlendSums {
    value: Vec<f32>,
    remainder: Vec<f32>,
}

impl DepthRenderer<'_> {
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
        let total: f64 = (lo..=hi).map(|j| Self::tent(d, j, t)).sum();
        Self::tent(d, k, t) / total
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
            .any(|&d| Self::tent(d, k, t) > 0.0)
    }

    /// For every frame, the strips it reaches; a frame that reaches none is not opened.
    fn reach_table(&self, plan: &StripPlan, transition: f32) -> Vec<Vec<StripSpan>> {
        (0..self.frames.frame_count())
            .map(|k| {
                plan.strips(self.size.height)
                    .filter(|span| {
                        let rows = span.y0 as usize / 2..(span.y0 + span.rows).div_ceil(2) as usize;
                        Self::frame_reaches(self.depth, rows, k, transition)
                    })
                    .collect()
            })
            .collect()
    }

    /// Starts the colour decode of frame `frame_index` and of the next `AHEAD` frames that
    /// reach a strip: at most `AHEAD + 1` decoded frames are held.
    fn will_open_ahead(&self, reach: &[Vec<StripSpan>], frame_index: usize) {
        if !reach[frame_index].is_empty() {
            self.frames.will_open(frame_index);
        }
        for j in (frame_index + 1..self.frames.frame_count())
            .filter(|&j| !reach[j].is_empty())
            .take(AHEAD)
        {
            self.frames.will_open(j);
        }
    }

    /// Adds frame `frame_index`'s share of the rows of `span` to `sums`.
    fn blend_strip(
        &self,
        frame_index: usize,
        span: StripSpan,
        strip: &StripF32,
        transition: f32,
        sums: &mut BlendSums,
    ) {
        let width = self.size.width as usize;
        let (depth, frames) = (self.depth, self.frames);
        let first = span.y0 as usize;
        let n = span.rows as usize;
        sums.value[first * width * 3..(first + n) * width * 3]
            .par_chunks_mut(width * 3)
            .zip(
                sums.remainder[first * width * 3..(first + n) * width * 3]
                    .par_chunks_mut(width * 3),
            )
            .enumerate()
            .for_each(|(r, (arow, rrow))| {
                let y = (first + r) as u32;
                let src = &strip.data[(span.core_offset() as usize + r) * width * 3..][..width * 3];
                for x in 0..width {
                    let d = Self::depth_at(depth, x as u32, y);
                    if Self::tent(d, frame_index, transition) > 0.0 {
                        let wt = Self::share(d, frame_index, frames.frame_count(), transition);
                        for c in 0..3 {
                            let i = x * 3 + c;
                            Self::add_compensated(&mut arow[i], &mut rrow[i], wt * src[i] as f64);
                        }
                    }
                }
            });
    }

    /// Blends every frame into one image: output = sum of `w_k * frame_k` over the
    /// sum of the weights, accumulated strip by strip in float32.
    pub fn blend(&self) -> Result<Rgb16> {
        let (w, h) = (self.size.width as usize, self.size.height as usize);
        debug_assert_eq!(
            (self.depth.width, self.depth.height),
            DepthAccumulator::half_size(self.size.width, self.size.height)
        );
        let t = self.transition_width.max(1.0);
        let plan = StripPlan::new(self.strip_rows, 2, 0);
        // Shares of the weights are normalised per pixel, so the sums are the
        // output; each is a pair of floats (value, rounding remainder).
        let mut sums = BlendSums {
            value: vec![0.0f32; w * h * 3],
            remainder: vec![0.0f32; w * h * 3],
        };
        // The strips each frame reaches; a frame that reaches none is not opened.
        let reach = self.reach_table(&plan, t);
        for k in 0..self.frames.frame_count() {
            let mut frame: Option<Box<dyn AlignedFrame>> = None;
            let reaching = &reach[k];
            // Colour decoded on demand starts for this frame and the next `AHEAD`.
            self.will_open_ahead(&reach, k);
            for (i, &span) in reaching.iter().enumerate() {
                self.cancel.check()?;
                let opened = match &mut frame {
                    Some(opened) => opened,
                    slot => slot.insert(self.frames.open_colour(k)?),
                };
                let strip = opened.strip(span);
                // The next strip resamples while this one is blended.
                if let Some(&next) = reaching.get(i + 1) {
                    opened.prefetch(next);
                }
                self.blend_strip(k, span, &strip, t, &mut sums);
            }
            self.sink
                .send(Progress::new(self.done_before + k + 1, self.total));
        }
        let data = sums
            .value
            .par_iter()
            .zip(&sums.remainder)
            .map(|(&v, &r)| {
                ((v as f64 + r as f64) * 65535.0)
                    .round()
                    .clamp(0.0, 65535.0) as u16
            })
            .collect();
        Rgb16::new(self.size.width, self.size.height, data)
    }
}
