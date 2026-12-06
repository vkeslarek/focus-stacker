//! Fusion of aligned frames in float32, one strip at a time.

pub mod depth_map;
pub mod focus;
pub mod pyramid;
pub mod pyramid_maximum;
pub mod strips;

pub use strips::{AlignedFrame, AlignedFrames, FusionMethod, StripPlan, StripSpan};

/// Wall-clock totals of the fusion's stages, summed over the run, so a speed
/// measurement can say where the time goes. Cheap enough to stay on.
pub mod timing {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    static RESAMPLE_DEPTH: AtomicU64 = AtomicU64::new(0);
    static RESAMPLE_BLEND: AtomicU64 = AtomicU64::new(0);
    static DEPTH: AtomicU64 = AtomicU64::new(0);
    static REGULARISE: AtomicU64 = AtomicU64::new(0);
    static BLEND: AtomicU64 = AtomicU64::new(0);
    static WRITE: AtomicU64 = AtomicU64::new(0);
    static WAIT: AtomicU64 = AtomicU64::new(0);
    static BLENDING: AtomicBool = AtomicBool::new(false);

    /// A stage of the fusion.
    #[derive(Clone, Copy)]
    pub enum Stage {
        /// Resampling a strip (the whole `strip` call, waiting included).
        Resample,
        /// The whole first pass: resample, focus measure, accumulation, regularisation.
        DepthPass,
        Regularise,
        /// The whole second pass: resample and blend.
        Blend,
        Write,
        /// The blend waiting for a frame's colour decode.
        DecodeWait,
    }

    impl Stage {
        /// Marks the start of the second pass, so resampling is counted there.
        pub fn blending(on: bool) {
            BLENDING.store(on, Ordering::Relaxed);
        }

        /// Adds the time since `since` to this stage's total.
        pub fn record(self, since: Instant) {
            let nanoseconds = since.elapsed().as_nanos() as u64;
            let slot = match self {
                Stage::Resample if BLENDING.load(Ordering::Relaxed) => &RESAMPLE_BLEND,
                Stage::Resample => &RESAMPLE_DEPTH,
                Stage::DepthPass => &DEPTH,
                Stage::Regularise => &REGULARISE,
                Stage::Blend => &BLEND,
                Stage::Write => &WRITE,
                Stage::DecodeWait => &WAIT,
            };
            slot.fetch_add(nanoseconds, Ordering::Relaxed);
        }

        /// Seconds per stage and zeroes the counters:
        /// `[resample (depth pass), resample (blend pass), depth pass, regularise, blend pass, write, decode wait]`.
        pub fn take_seconds() -> [f64; 7] {
            BLENDING.store(false, Ordering::Relaxed);
            [
                &RESAMPLE_DEPTH,
                &RESAMPLE_BLEND,
                &DEPTH,
                &REGULARISE,
                &BLEND,
                &WRITE,
                &WAIT,
            ]
            .map(|counter| Duration::from_nanos(counter.swap(0, Ordering::Relaxed)).as_secs_f64())
        }
    }
}
