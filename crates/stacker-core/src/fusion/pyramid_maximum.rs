//! PMax-style pyramid fusion: at every level of a Laplacian pyramid each pixel
//! takes the coefficients of the frame that is locally the most active.

use super::pyramid::LaplacianPyramid;
use super::strips::{AlignedFrames, FusionMethod, StripPlan, StripSpan};
use crate::image::{Plane, Rgb16, Size, StripF32};
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::{Error, Result};
use rayon::prelude::*;
use std::ops::RangeInclusive;

/// The settings of the pyramid fusion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PyramidParameters {
    /// Laplacian levels (the Gaussian base comes on top of them).
    pub levels: u32,
    /// Side of the square window that sums the coefficient magnitudes: 3, 5 or 7.
    pub activity_window: u32,
}

impl PyramidParameters {
    /// The Laplacian levels a user may pick.
    pub const LEVELS_RANGE: RangeInclusive<u32> = 3..=8;
    /// The activity window sides a user may pick, in pixels.
    pub const ACTIVITY_WINDOWS: [u32; 3] = [3, 5, 7];

    /// Checks both parameters against their ranges; the message names the one that is out.
    pub fn validate(&self) -> Result<()> {
        if !Self::LEVELS_RANGE.contains(&self.levels) {
            return Err(Error::Invalid(format!(
                "Pyramid levels must be between 3 and 8, got {}",
                self.levels
            )));
        }
        if !Self::ACTIVITY_WINDOWS.contains(&self.activity_window) {
            return Err(Error::Invalid(format!(
                "Activity window must be 3, 5 or 7 px, got {}",
                self.activity_window
            )));
        }
        Ok(())
    }
}

impl Default for PyramidParameters {
    fn default() -> Self {
        Self {
            levels: 6,
            activity_window: 3,
        }
    }
}

/// Rows per strip unless a test asks for another size.
pub const STRIP_ROWS: u32 = 512;

/// Activity within this share of the stored maximum counts as a tie: the
/// coefficients are blended instead of switched.
const TIE: f32 = 0.1;

/// The pyramid fusion method.
pub struct Pyramid {
    /// The settings of the pyramid fusion.
    pub parameters: PyramidParameters,
    /// The rows of a strip.
    pub strip_rows: u32,
}

impl Default for Pyramid {
    fn default() -> Self {
        Self::new(PyramidParameters::default())
    }
}

/// Whole-image state of one detail level.
struct Level {
    width: usize,
    height: usize,
    coefficients: Vec<f32>,
    activity: Vec<f32>,
}

/// One frame's coefficients and activity at the rows of a strip, to fold into a [`Level`].
#[derive(Clone, Copy)]
struct LevelUpdate<'a> {
    /// The frame's coefficients of the level, for the whole loaded strip.
    coefficients: &'a StripF32,
    /// The activity of those coefficients.
    activity: &'a [f32],
    /// First row of the level that the strip covers.
    first_row: usize,
    /// Rows of the level that the strip covers.
    rows: usize,
    /// Row of the loaded strip where `first_row` starts.
    offset: usize,
    /// Whether this is the first frame, which takes every coefficient.
    first_frame: bool,
}

impl Level {
    /// Folds one frame's coefficients into the stored ones at the rows of `update`.
    fn update(&mut self, update: &LevelUpdate) {
        let LevelUpdate {
            coefficients,
            activity,
            first_row,
            rows,
            offset,
            first_frame,
        } = *update;
        let width = self.width;
        self.coefficients[first_row * width * 3..(first_row + rows) * width * 3]
            .par_chunks_mut(width * 3)
            .zip(self.activity[first_row * width..(first_row + rows) * width].par_chunks_mut(width))
            .enumerate()
            .for_each(|(row, (crow, activity_row))| {
                let source = &coefficients.data[(offset + row) * width * 3..][..width * 3];
                let activities = &activity[(offset + row) * width..][..width];
                for x in 0..width {
                    let (candidate, current) = (activities[x], activity_row[x]);
                    // Weight of the new frame: 1 above the tie band, 0 below it.
                    let take = if first_frame {
                        1.0
                    } else if current > 0.0 {
                        ((candidate / current - (1.0 - TIE)) / (2.0 * TIE)).clamp(0.0, 1.0)
                    } else if candidate > 0.0 {
                        1.0
                    } else {
                        0.5
                    };
                    if take > 0.0 {
                        for channel in 0..3 {
                            crow[x * 3 + channel] +=
                                take * (source[x * 3 + channel] - crow[x * 3 + channel]);
                        }
                    }
                    activity_row[x] = current.max(candidate);
                }
            });
    }
}

/// The Gaussian base level on top of the detail levels, weighted by activity.
struct BaseLevel {
    width: usize,
    height: usize,
    colour: Vec<f32>,
    weight: Vec<f32>,
}

impl BaseLevel {
    /// Folds one strip's base coefficients into the weighted sum. The weight is
    /// the coarsest detail activity (`activity`) brought down to the base grid.
    fn fold(&mut self, pyramid: &LaplacianPyramid, activity: Plane, span: StripSpan, levels: u32) {
        let weight = LaplacianPyramid::reduce(&StripF32 {
            y0: 0,
            rows: activity.height,
            width: activity.width,
            channels: 1,
            data: activity.data,
        });
        let base = &pyramid.levels[levels as usize];
        let scale = 1usize << levels;
        let top = (span.y0 as usize) / scale;
        let base_width = self.width;
        let base_height = self.colour.len() / 3 / base_width;
        let bottom = ((span.y0 + span.rows) as usize)
            .div_ceil(scale)
            .min(base_height);
        let offset = top - (span.load_y0 as usize) / scale;
        for row in 0..bottom - top {
            for x in 0..base_width {
                let weight_value = weight.data[(offset + row) * base_width + x] + 1e-9;
                let at = (top + row) * base_width + x;
                self.weight[at] += weight_value;
                for channel in 0..3 {
                    self.colour[at * 3 + channel] +=
                        weight_value * base.data[((offset + row) * base_width + x) * 3 + channel];
                }
            }
        }
    }
}

/// Per-pixel minimum and maximum over the frames, as 16-bit codes.
struct PixelRange {
    width: usize,
    low: Vec<u16>,
    high: Vec<u16>,
}

impl PixelRange {
    /// Widens the range with the input at the core rows of `span`.
    fn fold(&mut self, strip: &StripF32, span: StripSpan) {
        let width = self.width;
        let off = span.core_offset() as usize;
        let (first, rows) = (span.y0 as usize, span.rows as usize);
        let core = &strip.data[off * width * 3..(off + rows) * width * 3];
        self.low[first * width * 3..(first + rows) * width * 3]
            .par_iter_mut()
            .zip(self.high[first * width * 3..(first + rows) * width * 3].par_iter_mut())
            .zip(core)
            .for_each(|((low, high), &value)| {
                let x = value * 65535.0;
                *low = (*low).min((x + 1e-3).floor().clamp(0.0, 65535.0) as u16);
                *high = (*high).max((x - 1e-3).ceil().clamp(0.0, 65535.0) as u16);
            });
    }
}

/// Everything the strips fold into: the detail levels, the base and the range.
struct Accumulators {
    levels: u32,
    detail: Vec<Level>,
    base: BaseLevel,
    range: PixelRange,
}

impl Accumulators {
    /// The size of level `level` of an image of `width` by `height`.
    fn level_size(width: usize, height: usize, level: u32) -> (usize, usize) {
        (width.div_ceil(1 << level), height.div_ceil(1 << level))
    }

    /// Empty accumulators for an image of `size` and `levels` detail levels.
    fn new(size: Size, levels: u32) -> Self {
        let (width, height) = (size.width as usize, size.height as usize);
        let detail: Vec<Level> = (0..levels)
            .map(|level| {
                let (level_width, level_height) = Self::level_size(width, height, level);
                Level {
                    width: level_width,
                    height: level_height,
                    coefficients: vec![0.0; level_width * level_height * 3],
                    activity: vec![0.0; level_width * level_height],
                }
            })
            .collect();
        let (base_width, base_height) = Self::level_size(width, height, levels);
        Accumulators {
            levels,
            detail,
            base: BaseLevel {
                width: base_width,
                height: base_height,
                colour: vec![0.0f32; base_width * base_height * 3],
                weight: vec![0.0f32; base_width * base_height],
            },
            range: PixelRange {
                width,
                low: vec![u16::MAX; width * height * 3],
                high: vec![0u16; width * height * 3],
            },
        }
    }

    /// Collapses the folded pyramid into the fused image, clamped to the range
    /// of the inputs.
    fn finish(mut self, size: Size) -> Result<Rgb16> {
        // Base: activity-weighted mean.
        for (base_pixel, weight) in self.base.colour.chunks_mut(3).zip(&self.base.weight) {
            base_pixel.iter_mut().for_each(|value| *value /= weight);
        }
        let mut pyramid = LaplacianPyramid {
            levels: self
                .detail
                .into_iter()
                .map(|low| StripF32 {
                    y0: 0,
                    rows: low.height as u32,
                    width: low.width as u32,
                    channels: 3,
                    data: low.coefficients,
                })
                .collect(),
        };
        pyramid.levels.push(StripF32 {
            y0: 0,
            rows: self.base.height as u32,
            width: self.base.width as u32,
            channels: 3,
            data: self.base.colour,
        });
        let fused = pyramid.collapse()?;
        let data = fused
            .data
            .par_iter()
            .zip(self.range.low.par_iter().zip(&self.range.high))
            .map(|(&value, (&low, &high))| {
                let code = Rgb16::code_from_unit(value);
                code.clamp(low, high)
            })
            .collect();
        Rgb16::new(size.width, size.height, data)
    }
}

impl FusionMethod for Pyramid {
    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Rgb16> {
        let frame_total = frames.frame_count();
        if frame_total == 0 {
            return Err(Error::Invalid("no frames to fuse".into()));
        }
        let levels = self.parameters.levels.max(1);
        let mut accumulators = Accumulators::new(size, levels);
        self.fold_frames(frames, size, sink, cancel, &mut accumulators)?;
        accumulators.finish(size)
    }
}

impl Pyramid {
    /// A pyramid fusion with `parameters`, folding strips of `STRIP_ROWS` rows.
    pub fn new(parameters: PyramidParameters) -> Self {
        Self {
            parameters,
            strip_rows: STRIP_ROWS,
        }
    }

    /// Rows a strip needs beyond its own for every output coefficient to match
    /// the whole-image pyramid: the pyramid's reach plus the activity window
    /// at the coarsest detail level.
    fn halo(&self) -> u32 {
        let reach = (self.parameters.activity_window / 2).max(1);
        LaplacianPyramid::halo(self.parameters.levels) + (reach << self.parameters.levels)
    }

    /// Sum of |luma of the coefficient| over a `window` x `window` square.
    fn activity(coefficients: &StripF32, window: u32) -> Plane {
        let data = coefficients
            .data
            .par_chunks(3)
            .map(|pixel| Rgb16::luma([pixel[0], pixel[1], pixel[2]]).abs())
            .collect();
        let magnitude = Plane {
            width: coefficients.width,
            height: coefficients.rows,
            data,
        };
        magnitude.box_sum(window / 2)
    }

    /// Folds every strip of every frame into `accumulators`, reporting progress per frame.
    fn fold_frames(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
        accumulators: &mut Accumulators,
    ) -> Result<()> {
        let frame_count = frames.frame_count();
        let plan = StripPlan::new(self.strip_rows, 1 << accumulators.levels, self.halo());
        for frame_index in 0..frame_count {
            let frame = frames.open(frame_index)?;
            let spans: Vec<_> = plan.strips(size.height).collect();
            for (position, &span) in spans.iter().enumerate() {
                cancel.check()?;
                let strip = frame.strip(span);
                // The next strip resamples while this one is folded.
                if let Some(&next) = spans.get(position + 1) {
                    frame.prefetch(next);
                }
                self.fold_strip(&strip, span, frame_index == 0, accumulators)?;
            }
            sink.send(Progress::new(frame_index + 1, frame_count));
        }
        Ok(())
    }

    /// Folds the detail levels of `pyramid` at the rows of `span` and returns
    /// the activity of the coarsest detail level.
    fn fold_detail(
        &self,
        pyramid: &LaplacianPyramid,
        span: StripSpan,
        first_frame: bool,
        detail: &mut [Level],
    ) -> Result<Plane> {
        let mut last_activity = None;
        for (level_index, level) in detail.iter_mut().enumerate() {
            let scale = 1usize << level_index;
            let coefficients = &pyramid.levels[level_index];
            let activity = Self::activity(coefficients, self.parameters.activity_window);
            let top = (span.y0 as usize) / scale;
            let bottom = ((span.y0 + span.rows) as usize)
                .div_ceil(scale)
                .min(level.height);
            let offset = top - (span.load_y0 as usize) / scale;
            level.update(&LevelUpdate {
                coefficients,
                activity: &activity.data,
                first_row: top,
                rows: bottom - top,
                offset,
                first_frame,
            });
            last_activity = Some(activity);
        }
        last_activity.ok_or_else(|| Error::Invalid("a pyramid has no detail level".into()))
    }

    /// Folds one strip of one frame into `accumulators`.
    fn fold_strip(
        &self,
        strip: &StripF32,
        span: StripSpan,
        first_frame: bool,
        accumulators: &mut Accumulators,
    ) -> Result<()> {
        accumulators.range.fold(strip, span);
        let pyramid = LaplacianPyramid::build(strip, accumulators.levels);
        let activity = self.fold_detail(&pyramid, span, first_frame, &mut accumulators.detail)?;
        // Base level, weighted by the coarsest detail activity brought down to its grid.
        accumulators
            .base
            .fold(&pyramid, activity, span, accumulators.levels);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pyramid with no detail level to fold is an `Err`, not a panic, so a caller that
    /// passes an empty level list learns of it.
    #[test]
    fn fold_detail_without_a_detail_level_is_an_error() {
        let pyramid = LaplacianPyramid { levels: Vec::new() };
        let span = StripSpan {
            y0: 0,
            rows: 8,
            load_y0: 0,
            load_rows: 8,
        };
        let result = Pyramid::default().fold_detail(&pyramid, span, true, &mut []);
        assert!(matches!(result, Err(Error::Invalid(_))), "got {result:?}");
    }
}
