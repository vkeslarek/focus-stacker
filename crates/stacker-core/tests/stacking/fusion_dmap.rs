//! Depth map fusion on the synthetic depth-band stack (STK-03).

use stacker_core::Error;
use stacker_core::fusion::FusionMethod;
use stacker_core::fusion::depth_map::fgs::FgsRegulariser;
use stacker_core::fusion::depth_map::guided::GuidedRegulariser;
use stacker_core::fusion::depth_map::{DepthMap, DepthMapParameters, DepthRenderer};
use stacker_core::image::Rgb16;
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::testkit::synthetic::{ImageMetrics, SyntheticStack};
use stacker_core_fixtures::{FusionRun, StackFrames, SyntheticBracket};
use std::sync::Mutex;

/// The depth map fusion of the shared depth-band stack matches the ground truth with a PSNR of at least 35 dB (STK-03).
#[test]
fn depth_map_fusion_psnr_at_least_35_decibels() {
    let peak_ratio = ImageMetrics::peak_signal_to_noise(
        FusionRun::fused_depth_map(),
        &SyntheticBracket::stack().ground_truth,
    );
    eprintln!("depth map PSNR {peak_ratio:.2} dB");
    assert!(peak_ratio >= 35.0, "PSNR {peak_ratio}");
}

/// No sample of the depth map fusion lies outside the range of the input frames, with the fast global smoother and with the guided filter (STK-03).
#[test]
fn depth_map_output_within_input_minimum_and_maximum() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let regularisers: [(
        &str,
        Box<dyn stacker_core::fusion::depth_map::regularise::DepthRegulariser>,
    ); 2] = [
        ("fgs", Box::new(FgsRegulariser::default())),
        ("guided", Box::new(GuidedRegulariser::default())),
    ];
    for (name, regulariser) in regularisers {
        let out = FusionRun::fuse(
            &DepthMap::new(DepthMapParameters::default(), regulariser),
            &frames,
            SyntheticBracket::SIZE,
        );
        let outside = frames.values_outside_input_range(&out);
        assert_eq!(
            outside, 0,
            "{name}: {outside} values outside the input range"
        );
    }
}

/// The depth map fusion equals an independent f64 tent blend of the same depth map in at least 99.9% of the samples and differs by at most one 16-bit step (STK-03).
#[test]
fn fusion_matches_float_reference_within_rounding() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let map = DepthMap::default();
    let out = FusionRun::fuse(&map, &frames, SyntheticBracket::SIZE);
    let depth = map
        .estimate_depth(
            &frames,
            SyntheticBracket::SIZE,
            &FusionRun::quiet,
            &CancelToken::new(),
        )
        .unwrap();
    // An independent f64 tent blend of the same depth.
    let (width, height) = (
        SyntheticBracket::SIZE.width as usize,
        SyntheticBracket::SIZE.height as usize,
    );
    let (mut equal, mut worst) = (0usize, 0i64);
    for y in 0..height {
        for x in 0..width {
            let band_position = DepthRenderer::depth_at(&depth, x as u32, y as u32) as f64;
            let weights: Vec<f64> = (0..SyntheticBracket::BANDS)
                .map(|band| (1.0 - (band_position - band as f64).abs()).max(0.0))
                .collect();
            let total: f64 = weights.iter().sum();
            for channel in 0..3 {
                let index = (y * width + x) * 3 + channel;
                let blended: f64 = weights
                    .iter()
                    .zip(&frames.0)
                    .map(|(weight, frame)| weight * Rgb16::unit_from_code(frame.data[index]) as f64)
                    .sum::<f64>()
                    / total;
                let want = (blended * 65535.0).round().clamp(0.0, 65535.0) as i64;
                let difference = (out.data[index] as i64 - want).abs();
                equal += (difference == 0) as usize;
                worst = worst.max(difference);
            }
        }
    }
    let share = equal as f64 / (width * height * 3) as f64;
    eprintln!(
        "float reference: {:.4}% equal, worst {worst} LSB",
        share * 100.0
    );
    assert!(share >= 0.999, "only {share} equal");
    assert!(worst <= 1, "worst difference {worst} LSB");
}

/// The depth map fusion is the same for strip heights of 2 to 128 rows and differs from every input frame (STK-03).
#[test]
fn depth_map_is_strip_size_invariant() {
    let size = stacker_core::image::Size {
        width: 301,
        height: 203,
    };
    let small = SyntheticStack::build(&SyntheticBracket::description(size, 4));
    let frames = StackFrames::of(&small);
    let reference = FusionRun::fuse(&DepthMap::default(), &frames, size);
    for rows in [2u32, 16, 50, 128] {
        let map = DepthMap {
            strip_rows: rows,
            ..DepthMap::default()
        };
        assert_eq!(
            FusionRun::fuse(&map, &frames, size),
            reference,
            "strip rows {rows}"
        );
    }
    // The fusion is not trivial: it differs from every single input frame.
    assert!(frames.0.iter().all(|frame| **frame != reference));
}

/// Depth map fusion stops with `Error::Cancelled` when cancelled before it starts and after its first progress event (STK-03).
#[test]
fn depth_map_stops_on_cancel() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let map = DepthMap::default();
    // Cancelled before the start: nothing is produced.
    let token = CancelToken::new();
    token.cancel();
    assert!(matches!(
        map.fuse(&frames, SyntheticBracket::SIZE, &FusionRun::quiet, &token),
        Err(Error::Cancelled)
    ));
    // Cancelled after the first frame operation: stops before finishing.
    let token = CancelToken::new();
    let events = Mutex::new(Vec::new());
    let sink = |progress: Progress| {
        events.lock().unwrap().push(progress);
        token.cancel();
    };
    assert!(matches!(
        map.fuse(&frames, SyntheticBracket::SIZE, &sink, &token),
        Err(Error::Cancelled)
    ));
    let events = events.into_inner().unwrap();
    assert_eq!(events, vec![Progress::new(1, 2 * SyntheticBracket::BANDS)]);
}

/// Within 16 px of a band boundary the depth map fusion error stays under 0.5% of full scale (Stack AC 15).
#[test]
fn depth_map_has_no_seam_at_band_boundaries() {
    let (near, far) = FusionRun::seam_errors(
        FusionRun::fused_depth_map(),
        &SyntheticBracket::stack().ground_truth,
        SyntheticBracket::BANDS,
    );
    eprintln!(
        "depth map seam: near {near:.2}, far {far:.2}, ratio {:.3}",
        near / far
    );
    // Stack AC 15: within 16 px of a band boundary the error stays under 0.5% of full scale.
    assert!(
        near <= 0.005 * 65535.0,
        "near-boundary MAE {near} exceeds 0.5% of full scale ({})",
        0.005 * 65535.0
    );
}
