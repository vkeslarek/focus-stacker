//! The frames of a synthetic stack as aligned frames for the fusion methods.

use stacker_core::Result;
use stacker_core::align::model::Transform;
use stacker_core::align::resample::resample_strip;
use stacker_core::fusion::{AlignedFrame, AlignedFrames, StripSpan};
use stacker_core::image::{Rect, Rgb16, StripF32};
use stacker_core::testkit::synth::SynthStack;
use std::sync::Arc;

/// One frame of a stack, read through the identity transform.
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
    /// The frames of `stack`.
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
