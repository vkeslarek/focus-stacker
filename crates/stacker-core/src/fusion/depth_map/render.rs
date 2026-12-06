//! Pass B: blend the frames with tent weights around the regularised depth.

use super::accumulator::DepthAccumulator;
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
        let (width, height) = (depth.width as usize, depth.height as usize);
        let source_x = (x as f32 / 2.0 - 0.25).clamp(0.0, (width - 1) as f32);
        let source_y = (y as f32 / 2.0 - 0.25).clamp(0.0, (height - 1) as f32);
        let (x0, y0) = (source_x.floor() as usize, source_y.floor() as usize);
        let (fraction_x, fraction_y) = (source_x - x0 as f32, source_y - y0 as f32);
        let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
        let top = depth.data[y0 * width + x0] * (1.0 - fraction_x)
            + depth.data[y0 * width + x1] * fraction_x;
        let bottom = depth.data[y1 * width + x0] * (1.0 - fraction_x)
            + depth.data[y1 * width + x1] * fraction_x;
        top * (1.0 - fraction_y) + bottom * fraction_y
    }

    /// Tent weight of frame `frame` at depth `depth_value`; `transition` is the transition width in
    /// frames. Weights are computed in f64: they are cheap and cost the blend no
    /// precision.
    pub fn tent(depth_value: f32, frame: usize, transition: f32) -> f64 {
        (1.0 - (depth_value as f64 - frame as f64).abs() / transition as f64).max(0.0)
    }

    /// The weight of frame `frame` at depth `depth_value` as a share of all `frame_count` frames' weights,
    /// so the shares of a pixel add up to one.
    fn share(depth_value: f32, frame: usize, frame_count: usize, transition: f32) -> f64 {
        let lowest = ((depth_value - transition).floor().max(0.0)) as usize;
        let highest = (((depth_value + transition).ceil()) as usize).min(frame_count - 1);
        let total: f64 = (lowest..=highest)
            .map(|candidate| Self::tent(depth_value, candidate, transition))
            .sum();
        Self::tent(depth_value, frame, transition) / total
    }

    /// Adds `term` to the two-float sum `(hi, lo)` without losing the bits a plain
    /// float32 addition drops (error-free transformation, float32 throughout).
    fn add_compensated(high: &mut f32, low: &mut f32, term: f64) {
        let term_high = term as f32;
        let term_low = (term - term_high as f64) as f32;
        let sum = *high + term_high;
        let virtual_term = sum - *high;
        let error = (*high - (sum - virtual_term)) + (term_high - virtual_term);
        *high = sum;
        *low += error + term_low;
    }

    /// Whether frame `frame` carries weight anywhere in the half-resolution rows
    /// `lo..hi` (and their bilinear neighbours).
    fn frame_reaches(
        depth: &Plane,
        rows: std::ops::Range<usize>,
        frame: usize,
        transition: f32,
    ) -> bool {
        let width = depth.width as usize;
        let (first, last) = (
            rows.start.saturating_sub(1),
            (rows.end + 1).min(depth.height as usize),
        );
        depth.data[first * width..last * width]
            .iter()
            .any(|&depth_value| Self::tent(depth_value, frame, transition) > 0.0)
    }

    /// For every frame, the strips it reaches; a frame that reaches none is not opened.
    fn reach_table(&self, plan: &StripPlan, transition: f32) -> Vec<Vec<StripSpan>> {
        (0..self.frames.frame_count())
            .map(|frame| {
                plan.strips(self.size.height)
                    .filter(|span| {
                        let rows = span.y0 as usize / 2..(span.y0 + span.rows).div_ceil(2) as usize;
                        Self::frame_reaches(self.depth, rows, frame, transition)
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
        for frame in (frame_index + 1..self.frames.frame_count())
            .filter(|&frame| !reach[frame].is_empty())
            .take(AHEAD)
        {
            self.frames.will_open(frame);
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
        let row_count = span.rows as usize;
        sums.value[first * width * 3..(first + row_count) * width * 3]
            .par_chunks_mut(width * 3)
            .zip(
                sums.remainder[first * width * 3..(first + row_count) * width * 3]
                    .par_chunks_mut(width * 3),
            )
            .enumerate()
            .for_each(|(row, (value_row, remainder_row))| {
                let y = (first + row) as u32;
                let source =
                    &strip.data[(span.core_offset() as usize + row) * width * 3..][..width * 3];
                for x in 0..width {
                    let depth_value = Self::depth_at(depth, x as u32, y);
                    if Self::tent(depth_value, frame_index, transition) > 0.0 {
                        let weight =
                            Self::share(depth_value, frame_index, frames.frame_count(), transition);
                        for channel in 0..3 {
                            let index = x * 3 + channel;
                            Self::add_compensated(
                                &mut value_row[index],
                                &mut remainder_row[index],
                                weight * source[index] as f64,
                            );
                        }
                    }
                }
            });
    }

    /// Blends every frame into one image: output = sum of `w_k * frame_k` over the
    /// sum of the weights, accumulated strip by strip in float32.
    pub fn blend(&self) -> Result<Rgb16> {
        let (width, height) = (self.size.width as usize, self.size.height as usize);
        debug_assert_eq!(
            (self.depth.width, self.depth.height),
            DepthAccumulator::half_size(self.size.width, self.size.height)
        );
        let transition = self.transition_width.max(1.0);
        let plan = StripPlan::new(self.strip_rows, 2, 0);
        // Shares of the weights are normalised per pixel, so the sums are the
        // output; each is a pair of floats (value, rounding remainder).
        let mut sums = BlendSums {
            value: vec![0.0f32; width * height * 3],
            remainder: vec![0.0f32; width * height * 3],
        };
        // The strips each frame reaches; a frame that reaches none is not opened.
        let reach = self.reach_table(&plan, transition);
        for frame_index in 0..self.frames.frame_count() {
            let mut frame: Option<Box<dyn AlignedFrame>> = None;
            let reaching = &reach[frame_index];
            // Colour decoded on demand starts for this frame and the next `AHEAD`.
            self.will_open_ahead(&reach, frame_index);
            for (position, &span) in reaching.iter().enumerate() {
                self.cancel.check()?;
                let opened = match &mut frame {
                    Some(opened) => opened,
                    slot => slot.insert(self.frames.open_colour(frame_index)?),
                };
                let strip = opened.strip(span);
                // The next strip resamples while this one is blended.
                if let Some(&next) = reaching.get(position + 1) {
                    opened.prefetch(next);
                }
                self.blend_strip(frame_index, span, &strip, transition, &mut sums);
            }
            self.sink.send(Progress::new(
                self.done_before + frame_index + 1,
                self.total,
            ));
        }
        let data = sums
            .value
            .par_iter()
            .zip(&sums.remainder)
            .map(|(&value, &remainder)| {
                ((value as f64 + remainder as f64) * 65535.0)
                    .round()
                    .clamp(0.0, 65535.0) as u16
            })
            .collect();
        Rgb16::new(self.size.width, self.size.height, data)
    }
}
