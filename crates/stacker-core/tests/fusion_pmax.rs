//! Pyramid fusion on the synthetic depth-band stack (STK-03).

use stacker_core::Error;
use stacker_core::fusion::FusionMethod;
use stacker_core::fusion::pmax::{Pyramid, PyramidParams};
use stacker_core::image::{Rgb16, Size};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::testkit::synth::{build_stack, psnr};
use stacker_core_fixtures::{FusionRun, StackFrames, SyntheticBracket};
use std::sync::{Mutex, OnceLock};

fn quiet(_: Progress) {}

fn fuse(method: &Pyramid, frames: &StackFrames, size: Size) -> Rgb16 {
    method
        .fuse(frames, size, &quiet, &CancelToken::new())
        .unwrap()
}

fn fused_default() -> &'static Rgb16 {
    static OUT: OnceLock<Rgb16> = OnceLock::new();
    OUT.get_or_init(|| {
        fuse(
            &Pyramid::default(),
            &StackFrames::of(SyntheticBracket::stack()),
            SyntheticBracket::SIZE,
        )
    })
}

#[test]
fn pyramid_fusion_psnr_at_least_35db() {
    let db = psnr(fused_default(), &SyntheticBracket::stack().ground_truth);
    eprintln!("pyramid PSNR {db:.2} dB");
    assert!(db >= 35.0, "PSNR {db}");
}

#[test]
fn pyramid_output_is_clamped_to_input_range() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let out = fused_default();
    let mut outside = 0usize;
    for i in 0..out.data.len() {
        let (lo, hi) = frames.0.iter().fold((u16::MAX, 0u16), |(lo, hi), f| {
            (lo.min(f.data[i]), hi.max(f.data[i]))
        });
        if out.data[i] < lo || out.data[i] > hi {
            outside += 1;
        }
    }
    assert_eq!(outside, 0, "{outside} values outside the input range");
}

#[test]
fn pyramid_is_strip_size_invariant() {
    let size = Size {
        width: 301,
        height: 203,
    };
    let small = build_stack(&SyntheticBracket::spec(size, 4));
    let frames = StackFrames::of(&small);
    for params in [
        PyramidParams::default(),
        PyramidParams {
            levels: 4,
            activity_window: 7,
        },
    ] {
        let reference = fuse(&Pyramid::new(params), &frames, size);
        for rows in [1u32, 64, 100] {
            let mut method = Pyramid::new(params);
            method.strip_rows = rows;
            assert_eq!(
                fuse(&method, &frames, size),
                reference,
                "{params:?}, strip rows {rows}"
            );
        }
        assert!(frames.0.iter().all(|f| **f != reference));
    }
}

#[test]
fn pyramid_stops_on_cancel() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let method = Pyramid::default();
    let token = CancelToken::new();
    token.cancel();
    assert!(matches!(
        method.fuse(&frames, SyntheticBracket::SIZE, &quiet, &token),
        Err(Error::Cancelled)
    ));
    let token = CancelToken::new();
    let events = Mutex::new(Vec::new());
    let sink = |p: Progress| {
        events.lock().unwrap().push(p);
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

#[test]
fn pyramid_has_no_seam_at_band_boundaries() {
    let (near, far) = FusionRun::seam_errors(
        fused_default(),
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
