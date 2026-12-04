//! Fusion of aligned frames in float32, one strip at a time.

pub mod dmap;
pub mod focus;
pub mod pmax;
pub mod pyramid;
pub mod strips;

pub use strips::{AlignedFrame, AlignedFrames, FusionMethod, StripPlan, StripSpan};
