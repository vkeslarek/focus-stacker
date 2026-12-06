//! The Depth map fusion method: find where each block of the image is sharpest
//! over the stack, regularise that depth, and blend the frames around it.

pub mod accum;
pub mod fgs;
pub mod guided;
pub mod regularise;
pub mod render;

use self::accum::DepthAccumulator;
use self::fgs::FgsRegulariser;
use self::regularise::{DepthPlane, DepthRegulariser};
use super::focus::{FOCUS_HALO, FocusMeasure};
use super::strips::{AlignedFrames, FusionMethod, StripPlan};
use super::timing;
use crate::image::{Plane, Rgb16, Size};
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::{Error, Result};

pub use self::render::DepthRenderer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthMapParams {
    /// Smoothing radius of the depth map in full-resolution pixels.
    pub smoothing_radius: f32,
    /// Width of the blend between neighbouring frames, in frames.
    pub transition_width: f32,
}

impl Default for DepthMapParams {
    fn default() -> Self {
        Self {
            smoothing_radius: 16.0,
            transition_width: 1.0,
        }
    }
}

/// Rows per strip unless a test asks for another size.
pub const STRIP_ROWS: u32 = 512;

pub struct DepthMap {
    pub params: DepthMapParams,
    pub regulariser: Box<dyn DepthRegulariser>,
    pub strip_rows: u32,
}

impl DepthMap {
    pub fn new(params: DepthMapParams, regulariser: Box<dyn DepthRegulariser>) -> Self {
        Self {
            params,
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
        self.depth_pass(frames, size, 0, 2 * frames.len(), sink, cancel)
    }

    fn depth_pass(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        done_before: usize,
        total: usize,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Plane> {
        let n = frames.len();
        if n == 0 {
            return Err(Error::Invalid("no frames to fuse".into()));
        }
        let (hw, hh) = DepthAccumulator::half_size(size.width, size.height);
        let mut acc = DepthAccumulator::new(hw, hh, n);
        let plan = StripPlan::new(self.strip_rows, 2, FOCUS_HALO);
        let mut floors = Vec::with_capacity(n);
        for k in 0..n {
            let frame = frames.open(k)?;
            // Samples of the measure on a fixed grid of the whole image, so the
            // noise floor does not depend on the strip size.
            let mut samples = Vec::new();
            let spans: Vec<_> = plan.strips(size.height).collect();
            for &span in &spans {
                cancel.check()?;
                let luma = frame.luma_strip(span);
                let measure = FocusMeasure::of(&luma);
                let (off, rows) = (span.core_offset(), span.rows);
                for r in (0..rows).filter(|r| (span.y0 + r) % 4 == 0) {
                    let row =
                        &measure.data[((off + r) * size.width) as usize..][..size.width as usize];
                    samples.extend(row.iter().step_by(4));
                }
                acc.update(
                    k,
                    span.y0 / 2,
                    rows.div_ceil(2),
                    &DepthAccumulator::halve_rows(&measure, off, rows),
                    &DepthAccumulator::halve_rows(&luma, off, rows),
                );
            }
            floors.push(FocusMeasure::noise_floor(&samples));
            sink.send(Progress::new(done_before + k + 1, total));
        }
        let tau = 3.0 * FocusMeasure::noise_floor(&floors);
        let depth = DepthPlane::subframe_index(&acc);
        let conf = DepthPlane::confidence(&acc, tau);
        let depth = DepthPlane::weighted_median_5x5(&depth, &conf);
        let guide = Plane {
            width: hw,
            height: hh,
            data: acc.guide,
        };
        let began = std::time::Instant::now();
        let mut regular = self.regulariser.regularise(
            &depth,
            &conf,
            &guide,
            (self.params.smoothing_radius / 2.0).max(1.0),
        );
        timing::Stage::Regularise.record(began);
        let top = (n - 1) as f32;
        regular.data.iter_mut().for_each(|d| *d = d.clamp(0.0, top));
        Ok(regular)
    }
}

impl Default for DepthMap {
    fn default() -> Self {
        Self::new(
            DepthMapParams::default(),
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
        let total = 2 * frames.len();
        let began = std::time::Instant::now();
        let depth = self.depth_pass(frames, size, 0, total, sink, cancel)?;
        timing::Stage::DepthPass.record(began);
        timing::Stage::blending(true);
        let began = std::time::Instant::now();
        let image = DepthRenderer {
            frames,
            size,
            depth: &depth,
            transition_width: self.params.transition_width,
            strip_rows: self.strip_rows,
            done_before: frames.len(),
            total,
            sink,
            cancel,
        }
        .blend();
        timing::Stage::Blend.record(began);
        image
    }
}
