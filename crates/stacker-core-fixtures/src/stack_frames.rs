//! The frames of a synthetic stack as aligned frames for the fusion methods.

use stacker_core::Result;
use stacker_core::align::model::Transform;
use stacker_core::align::resample::Resampler;
use stacker_core::fusion::{AlignedFrame, AlignedFrames, StripSpan};
use stacker_core::image::{Rectangle, Rgb16, StripF32};
use stacker_core::testkit::synthetic::SyntheticStack;
use std::sync::Arc;

/// One frame of a stack, read through the identity transform.
struct Frame(Arc<Rgb16>);

impl AlignedFrame for Frame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        let crop = Rectangle {
            x: 0,
            y: 0,
            width: self.0.width,
            height: self.0.height,
        };
        Resampler::strip(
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
    pub fn of(stack: &SyntheticStack) -> Self {
        Self(
            stack
                .frames
                .iter()
                .map(|frame| frame.image.clone())
                .collect(),
        )
    }

    /// How many samples of `output` lie outside the range the frames span at the same position,
    /// which a convex blend of the frames never does.
    pub fn values_outside_input_range(&self, output: &Rgb16) -> usize {
        let mut outside = 0usize;
        for index in 0..output.data.len() {
            let (minimum, maximum) =
                self.0
                    .iter()
                    .fold((u16::MAX, 0u16), |(minimum, maximum), frame| {
                        (
                            minimum.min(frame.data[index]),
                            maximum.max(frame.data[index]),
                        )
                    });
            if output.data[index] < minimum || output.data[index] > maximum {
                outside += 1;
            }
        }
        outside
    }
}

impl AlignedFrames for StackFrames {
    fn frame_count(&self) -> usize {
        self.0.len()
    }

    fn open(&self, frame: usize) -> Result<Box<dyn AlignedFrame>> {
        Ok(Box::new(Frame(self.0[frame].clone())))
    }
}
