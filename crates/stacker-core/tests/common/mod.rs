//! Shared fixtures of the fusion tests: the depth-band stack of design.md and
//! its aligned-frame adapter.

#![allow(dead_code)]

use stacker_core::Result;
use stacker_core::align::model::Transform;
use stacker_core::align::resample::resample_strip;
use stacker_core::fusion::{AlignedFrame, AlignedFrames, StripSpan};
use stacker_core::image::{Rect, Rgb16, Size, StripF32};
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack};
use std::sync::{Arc, OnceLock};

pub const SIZE: Size = Size {
    width: 1200,
    height: 800,
};
pub const BANDS: usize = 6;

pub fn spec(size: Size, frames: usize) -> StackSpec {
    StackSpec {
        size,
        frames,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 2.0,
        transforms: vec![],
        seed: 31,
    }
}

/// The 1200 x 800 stack with 6 diagonal depth bands (identity geometry).
pub fn stack() -> &'static SynthStack {
    static STACK: OnceLock<SynthStack> = OnceLock::new();
    STACK.get_or_init(|| build_stack(&spec(SIZE, BANDS)))
}

struct Frame(Arc<Rgb16>);

impl AlignedFrame for Frame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        let crop = Rect {
            x: 0,
            y: 0,
            width: self.0.width,
            height: self.0.height,
        };
        resample_strip(
            &self.0,
            &Transform::identity(),
            crop,
            span.load_y0,
            span.load_rows,
        )
    }
}

/// The frames of a stack, which already share the reference geometry.
pub struct StackFrames(pub Vec<Arc<Rgb16>>);

impl StackFrames {
    pub fn of(stack: &SynthStack) -> Self {
        Self(stack.frames.iter().map(|f| f.image.clone()).collect())
    }
}

impl AlignedFrames for StackFrames {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn open(&self, k: usize) -> Result<Box<dyn AlignedFrame>> {
        Ok(Box::new(Frame(self.0[k].clone())))
    }
}

/// Mean absolute error against `truth` over the samples within 16 px of a band
/// boundary and over all other samples: `(near, far)`.
pub fn seam_errors(out: &Rgb16, truth: &Rgb16, bands: usize) -> (f64, f64) {
    let (w, h) = (out.width as usize, out.height as usize);
    let step = (w + h) as f64 / bands as f64;
    let (mut near, mut far) = ((0.0f64, 0usize), (0.0f64, 0usize));
    for y in 0..h {
        for x in 0..w {
            // Diagonal bands: the boundary j is the line x + y = j * step.
            let s = x as f64 + y as f64 + 1.0;
            let dist = (1..bands)
                .map(|j| (s - j as f64 * step).abs() / std::f64::consts::SQRT_2)
                .fold(f64::INFINITY, f64::min);
            let e: f64 = (0..3)
                .map(|c| {
                    (out.data[(y * w + x) * 3 + c] as f64 - truth.data[(y * w + x) * 3 + c] as f64)
                        .abs()
                })
                .sum();
            let slot = if dist <= 16.0 { &mut near } else { &mut far };
            slot.0 += e;
            slot.1 += 3;
        }
    }
    (near.0 / near.1 as f64, far.0 / far.1 as f64)
}
