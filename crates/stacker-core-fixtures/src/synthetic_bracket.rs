//! The synthetic depth-band stack that the fusion tests share.

use stacker_core::image::Size;
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack};
use std::sync::OnceLock;

/// A synthetic focus bracket: frames of a scene with depth bands, each sharp in one band.
pub struct SyntheticBracket;

impl SyntheticBracket {
    /// The size of the shared stack. Light tests (the user ordered small data that validates the
    /// algorithm, not scale or memory): 640 x 427 instead of 1200 x 800.
    pub const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    /// The number of depth bands, and so of frames, of the shared stack.
    pub const BANDS: usize = 6;

    /// The spec of a stack of `frames` frames of `size` with diagonal depth bands.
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

    /// The 640 x 427 stack with 6 diagonal depth bands (identity geometry).
    pub fn stack() -> &'static SynthStack {
        static STACK: OnceLock<SynthStack> = OnceLock::new();
        STACK.get_or_init(|| build_stack(&Self::spec(Self::SIZE, Self::BANDS)))
    }
}
