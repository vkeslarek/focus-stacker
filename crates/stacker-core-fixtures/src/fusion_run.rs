//! Runs the fusion methods on the shared stack and compares results with the ground truth.

use crate::{StackFrames, SyntheticBracket};
use stacker_core::fusion::FusionMethod;
use stacker_core::fusion::depth_map::DepthMap;
use stacker_core::fusion::pyramid_maximum::Pyramid;
use stacker_core::image::{Rgb16, Size};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::testkit::files::TestFiles;
use std::path::Path;
use std::sync::OnceLock;

/// Runs the fusion methods on the shared stack and compares results with the ground truth.
pub struct FusionRun;

impl FusionRun {
    /// A progress sink that ignores every event.
    pub fn quiet(_: Progress) {}

    /// The fusion of `frames` with `method`, which must not fail.
    pub fn fuse(method: &dyn FusionMethod, frames: &StackFrames, size: Size) -> Rgb16 {
        method
            .fuse(frames, size, &Self::quiet, &CancelToken::new())
            .unwrap()
    }

    /// The depth map fusion of the shared stack with default parameters, computed once.
    pub fn fused_depth_map() -> &'static Rgb16 {
        static OUT: OnceLock<Rgb16> = OnceLock::new();
        OUT.get_or_init(|| {
            Self::fuse(
                &DepthMap::default(),
                &StackFrames::of(SyntheticBracket::stack()),
                SyntheticBracket::SIZE,
            )
        })
    }

    /// The pyramid fusion of the shared stack with default parameters, computed once.
    pub fn fused_pyramid() -> &'static Rgb16 {
        static OUT: OnceLock<Rgb16> = OnceLock::new();
        OUT.get_or_init(|| {
            Self::fuse(
                &Pyramid::default(),
                &StackFrames::of(SyntheticBracket::stack()),
                SyntheticBracket::SIZE,
            )
        })
    }

    /// Mean absolute error against `truth` over the samples within 16 px of a band
    /// boundary and over all other samples: `(near, far)`.
    pub fn seam_errors(out: &Rgb16, truth: &Rgb16, bands: usize) -> (f64, f64) {
        let (width, height) = (out.width as usize, out.height as usize);
        let step = (width + height) as f64 / bands as f64;
        let (mut near, mut far) = ((0.0f64, 0usize), (0.0f64, 0usize));
        for y in 0..height {
            for x in 0..width {
                // Diagonal bands: the boundary j is the line x + y = j * step.
                let diagonal = x as f64 + y as f64 + 1.0;
                let distance = (1..bands)
                    .map(|boundary| {
                        (diagonal - boundary as f64 * step).abs() / std::f64::consts::SQRT_2
                    })
                    .fold(f64::INFINITY, f64::min);
                let error: f64 = (0..3)
                    .map(|channel| {
                        (out.data[(y * width + x) * 3 + channel] as f64
                            - truth.data[(y * width + x) * 3 + channel] as f64)
                            .abs()
                    })
                    .sum();
                let slot = if distance <= 16.0 {
                    &mut near
                } else {
                    &mut far
                };
                slot.0 += error;
                slot.1 += 3;
            }
        }
        (near.0 / near.1 as f64, far.0 / far.1 as f64)
    }

    /// The ground truth as the pipeline sees a frame file: written as a TIFF and
    /// decoded to the working encoding (A5), which is what the output is in.
    pub fn truth_as_decoded(truth: &Rgb16, directory: &Path) -> Rgb16 {
        // A fresh name per call: libvips caches loads by file name.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = directory.join(format!("truth_probe_{n}.tif", n = number));
        TestFiles::write_tiff(&path, truth, true, None).unwrap();
        let decoded = stacker_core::io::raster::RasterDecoder::decode(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        decoded
    }

    /// The best PSNR of `out` against any placement inside `truth`, since the
    /// crop's offset is the alignment's business.
    pub fn best_psnr_in(truth: &Rgb16, out: &Rgb16) -> f64 {
        let (truth_width, truth_height) = (truth.width as usize, truth.height as usize);
        let (output_width, output_height) = (out.width as usize, out.height as usize);
        assert!(
            output_width <= truth_width
                && output_height <= truth_height
                && truth_width - output_width <= 8
                && truth_height - output_height <= 8
        );
        let mut best = 0.0f64;
        for offset_y in 0..=truth_height - output_height {
            for offset_x in 0..=truth_width - output_width {
                let mut data = Vec::with_capacity(output_width * output_height * 3);
                for y in 0..output_height {
                    let from = ((offset_y + y) * truth_width + offset_x) * 3;
                    data.extend_from_slice(&truth.data[from..from + output_width * 3]);
                }
                let cut = Rgb16::new(output_width as u32, output_height as u32, data).unwrap();
                best = best.max(
                    stacker_core::testkit::synthetic::ImageMetrics::peak_signal_to_noise(out, &cut),
                );
            }
        }
        best
    }
}
