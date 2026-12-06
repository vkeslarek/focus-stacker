//! The Depth map fusion method: find where each block of the image is sharpest
//! over the stack, regularise that depth, and blend the frames around it.

pub mod accumulator;
pub mod fgs;
pub mod guided;
pub mod regularise;
pub mod render;

use self::accumulator::DepthAccumulator;
use self::fgs::FgsRegulariser;
use self::regularise::{DepthPlane, DepthRegulariser};
use super::focus::{FOCUS_HALO, FocusMeasure};
use super::strips::{AlignedFrames, FusionMethod, StripPlan};
use super::timing;
use crate::image::{Plane, Rgb16, Size};
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::{Error, Result};

pub use self::render::DepthRenderer;

/// The settings of the depth map fusion as the fusion reads them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthMapParameters {
    /// Smoothing radius of the depth map in full-resolution pixels.
    pub smoothing_radius: f32,
    /// Width of the blend between neighbouring frames, in frames.
    pub transition_width: f32,
}

impl Default for DepthMapParameters {
    fn default() -> Self {
        Self {
            smoothing_radius: 16.0,
            transition_width: 1.0,
        }
    }
}

/// Rows per strip unless a test asks for another size.
pub const STRIP_ROWS: u32 = 512;

/// The depth map fusion method.
pub struct DepthMap {
    /// The settings of the depth-map fusion.
    pub parameters: DepthMapParameters,
    /// The filter that regularises the depth.
    pub regulariser: Box<dyn DepthRegulariser>,
    /// The rows of a strip.
    pub strip_rows: u32,
}

impl DepthMap {
    /// A depth map fusion with `parameters` and `regulariser`, and the default strip height.
    pub fn new(parameters: DepthMapParameters, regulariser: Box<dyn DepthRegulariser>) -> Self {
        Self {
            parameters,
            regulariser,
            strip_rows: STRIP_ROWS,
        }
    }

    /// Pass A and the preparation between the passes: the regularised depth
    /// of every 2 x 2 block, as a frame index with a fraction.
    pub fn estimate_depth(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Plane> {
        self.depth_pass(frames, size, 0, 2 * frames.frame_count(), sink, cancel)
    }

    /// Pass A over all frames, then the regularisation of the accumulated depth.
    fn depth_pass(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        done_before: usize,
        total: usize,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Plane> {
        let frame_total = frames.frame_count();
        if frame_total == 0 {
            return Err(Error::Invalid("no frames to fuse".into()));
        }
        let (half_width, half_height) = DepthAccumulator::half_size(size.width, size.height);
        let mut accumulator = DepthAccumulator::new(half_width, half_height, frame_total);
        let plan = StripPlan::new(self.strip_rows, 2, FOCUS_HALO);
        let mut floors = Vec::with_capacity(frame_total);
        for frame in 0..frame_total {
            floors.push(Self::add_frame(
                frames,
                size,
                &plan,
                frame,
                &mut accumulator,
                cancel,
            )?);
            sink.send(Progress::new(done_before + frame + 1, total));
        }
        self.regularise_depth(accumulator, &floors, (half_width, half_height))
    }

    /// Adds frame `frame_index` to `accumulator`, strip by strip, and returns the noise floor of
    /// its focus
    /// measure, taken on a fixed grid of the whole image so that it does not depend on the
    /// strip size.
    fn add_frame(
        frames: &dyn AlignedFrames,
        size: Size,
        plan: &StripPlan,
        frame_index: usize,
        accumulator: &mut DepthAccumulator,
        cancel: &CancelToken,
    ) -> Result<f32> {
        let frame = frames.open(frame_index)?;
        let mut samples = Vec::new();
        let spans: Vec<_> = plan.strips(size.height).collect();
        for &span in &spans {
            cancel.check()?;
            let luma = frame.luma_strip(span);
            let measure = FocusMeasure::of(&luma);
            let (off, rows) = (span.core_offset(), span.rows);
            for offset_row in (0..rows).filter(|offset_row| (span.y0 + offset_row) % 4 == 0) {
                let row = &measure.data[((off + offset_row) * size.width) as usize..]
                    [..size.width as usize];
                samples.extend(row.iter().step_by(4));
            }
            accumulator.update(
                frame_index,
                span.y0 / 2,
                rows.div_ceil(2),
                &DepthAccumulator::halve_rows(&measure, off, rows),
                &DepthAccumulator::halve_rows(&luma, off, rows),
            );
        }
        Ok(FocusMeasure::noise_floor(&samples))
    }

    /// The depth of the accumulated frames as a plane of `half` blocks, regularised and
    /// clamped to the frame indices.
    fn regularise_depth(
        &self,
        accumulator: DepthAccumulator,
        floors: &[f32],
        half: (u32, u32),
    ) -> Result<Plane> {
        let tau = 3.0 * FocusMeasure::noise_floor(floors);
        let depth = DepthPlane::subframe_index(&accumulator);
        let confidence = DepthPlane::confidence(&accumulator, tau);
        let depth = DepthPlane::weighted_median_5x5(&depth, &confidence);
        let guide = Plane {
            width: half.0,
            height: half.1,
            data: accumulator.guide,
        };
        let began = std::time::Instant::now();
        let mut regular = self.regulariser.regularise(
            &depth,
            &confidence,
            &guide,
            (self.parameters.smoothing_radius / 2.0).max(1.0),
        );
        timing::Stage::Regularise.record(began);
        let top = (floors.len() - 1) as f32;
        regular
            .data
            .iter_mut()
            .for_each(|value| *value = value.clamp(0.0, top));
        Ok(regular)
    }
}

impl Default for DepthMap {
    fn default() -> Self {
        Self::new(
            DepthMapParameters::default(),
            Box::new(FgsRegulariser::default()),
        )
    }
}

impl FusionMethod for DepthMap {
    fn needs_colour_cache(&self) -> bool {
        false
    }

    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Rgb16> {
        let total = 2 * frames.frame_count();
        let began = std::time::Instant::now();
        let depth = self.depth_pass(frames, size, 0, total, sink, cancel)?;
        timing::Stage::DepthPass.record(began);
        timing::Stage::blending(true);
        let began = std::time::Instant::now();
        let image = DepthRenderer {
            frames,
            size,
            depth: &depth,
            transition_width: self.parameters.transition_width,
            strip_rows: self.strip_rows,
            done_before: frames.frame_count(),
            total,
            sink,
            cancel,
        }
        .blend();
        timing::Stage::Blend.record(began);
        image
    }
}
