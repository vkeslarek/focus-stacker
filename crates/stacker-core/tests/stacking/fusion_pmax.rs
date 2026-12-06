//! Pyramid fusion on the synthetic depth-band stack (STK-03).

use stacker_core::Error;
use stacker_core::fusion::FusionMethod;
use stacker_core::fusion::pyramid_maximum::{Pyramid, PyramidParameters};
use stacker_core::image::Size;
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::testkit::synthetic::{ImageMetrics, SyntheticStack};
use stacker_core_fixtures::{FusionRun, StackFrames, SyntheticBracket};
use std::sync::Mutex;

/// The pyramid fusion of the shared depth-band stack matches the ground truth with a PSNR of at least 35 dB (STK-03).
#[test]
fn pyramid_fusion_psnr_at_least_35_decibels() {
    let peak_ratio = ImageMetrics::peak_signal_to_noise(
        FusionRun::fused_pyramid(),
        &SyntheticBracket::stack().ground_truth,
    );
    eprintln!("pyramid PSNR {peak_ratio:.2} dB");
    assert!(peak_ratio >= 35.0, "PSNR {peak_ratio}");
}

/// No sample of the pyramid fusion lies outside the range of the input frames at that position (STK-03).
#[test]
fn pyramid_output_is_clamped_to_input_range() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let out = FusionRun::fused_pyramid();
    let outside = frames.values_outside_input_range(out);
    assert_eq!(outside, 0, "{outside} values outside the input range");
}

/// The pyramid fusion is the same for strip heights of 1, 64 and 100 rows, with default and custom parameters, and differs from every input frame (STK-03).
#[test]
fn pyramid_is_strip_size_invariant() {
    let size = Size {
        width: 301,
        height: 203,
    };
    let small = SyntheticStack::build(&SyntheticBracket::description(size, 4));
    let frames = StackFrames::of(&small);
    for parameters in [
        PyramidParameters::default(),
        PyramidParameters {
            levels: 4,
            activity_window: 7,
        },
    ] {
        let reference = FusionRun::fuse(&Pyramid::new(parameters), &frames, size);
        for rows in [1u32, 64, 100] {
            let mut method = Pyramid::new(parameters);
            method.strip_rows = rows;
            assert_eq!(
                FusionRun::fuse(&method, &frames, size),
                reference,
                "{parameters:?}, strip rows {rows}"
            );
        }
        assert!(frames.0.iter().all(|frame| **frame != reference));
    }
}

/// Pyramid fusion stops with `Error::Cancelled` when cancelled before it starts and after its first progress event (STK-03).
#[test]
fn pyramid_stops_on_cancel() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let method = Pyramid::default();
    let token = CancelToken::new();
    token.cancel();
    assert!(matches!(
        method.fuse(&frames, SyntheticBracket::SIZE, &FusionRun::quiet, &token),
        Err(Error::Cancelled)
    ));
    let token = CancelToken::new();
    let events = Mutex::new(Vec::new());
    let sink = |progress: Progress| {
        events.lock().unwrap().push(progress);
        token.cancel();
    };
    assert!(matches!(
        method.fuse(&frames, SyntheticBracket::SIZE, &sink, &token),
        Err(Error::Cancelled)
    ));
    assert_eq!(
        events.into_inner().unwrap(),
        vec![Progress::new(1, SyntheticBracket::BANDS)]
    );
}

/// Within 16 px of a band boundary the pyramid fusion error stays under 0.5% of full scale (Stack AC 15).
#[test]
fn pyramid_has_no_seam_at_band_boundaries() {
    let (near, far) = FusionRun::seam_errors(
        FusionRun::fused_pyramid(),
        &SyntheticBracket::stack().ground_truth,
        SyntheticBracket::BANDS,
    );
    eprintln!(
        "pyramid seam: near {near:.2}, far {far:.2}, ratio {:.3}",
        near / far
    );
    // Stack AC 15: within 16 px of a band boundary the error stays under 0.5% of full scale.
    assert!(
        near <= 0.005 * 65535.0,
        "near-boundary MAE {near} exceeds 0.5% of full scale ({})",
        0.005 * 65535.0
    );
}
