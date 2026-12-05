//! Depth map fusion on the synthetic depth-band stack (STK-03).

use stacker_core::Error;
use stacker_core::fusion::FusionMethod;
use stacker_core::fusion::dmap::fgs::FgsRegulariser;
use stacker_core::fusion::dmap::guided::GuidedRegulariser;
use stacker_core::fusion::dmap::{DepthMap, DepthMapParams, depth_at};
use stacker_core::image::{Rgb16, u16_to_f32};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::testkit::synth::{build_stack, psnr};
use stacker_core_fixtures::{FusionRun, StackFrames, SyntheticBracket};
use std::sync::Mutex;

fn quiet(_: Progress) {}

fn fuse(map: &DepthMap, frames: &StackFrames, size: stacker_core::image::Size) -> Rgb16 {
    map.fuse(frames, size, &quiet, &CancelToken::new()).unwrap()
}

fn fused_default() -> &'static Rgb16 {
    static OUT: std::sync::OnceLock<Rgb16> = std::sync::OnceLock::new();
    OUT.get_or_init(|| {
        fuse(
            &DepthMap::default(),
            &StackFrames::of(SyntheticBracket::stack()),
            SyntheticBracket::SIZE,
        )
    })
}

#[test]
fn depth_map_fusion_psnr_at_least_35db() {
    let db = psnr(fused_default(), &SyntheticBracket::stack().ground_truth);
    eprintln!("depth map PSNR {db:.2} dB");
    assert!(db >= 35.0, "PSNR {db}");
}

#[test]
fn depth_map_output_within_input_min_max() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let regularisers: [(
        &str,
        Box<dyn stacker_core::fusion::dmap::regularise::DepthRegulariser>,
    ); 2] = [
        ("fgs", Box::new(FgsRegulariser::default())),
        ("guided", Box::new(GuidedRegulariser::default())),
    ];
    for (name, reg) in regularisers {
        let out = fuse(
            &DepthMap::new(DepthMapParams::default(), reg),
            &frames,
            SyntheticBracket::SIZE,
        );
        let mut outside = 0usize;
        for i in 0..out.data.len() {
            let (lo, hi) = frames.0.iter().fold((u16::MAX, 0u16), |(lo, hi), f| {
                (lo.min(f.data[i]), hi.max(f.data[i]))
            });
            if out.data[i] < lo || out.data[i] > hi {
                outside += 1;
            }
        }
        assert_eq!(
            outside, 0,
            "{name}: {outside} values outside the input range"
        );
    }
}

#[test]
fn fusion_matches_float_reference_within_rounding() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let map = DepthMap::default();
    let out = fuse(&map, &frames, SyntheticBracket::SIZE);
    let depth = map
        .estimate_depth(&frames, SyntheticBracket::SIZE, &quiet, &CancelToken::new())
        .unwrap();
    // An independent f64 tent blend of the same depth.
    let (w, h) = (
        SyntheticBracket::SIZE.width as usize,
        SyntheticBracket::SIZE.height as usize,
    );
    let (mut equal, mut worst) = (0usize, 0i64);
    for y in 0..h {
        for x in 0..w {
            let d = depth_at(&depth, x as u32, y as u32) as f64;
            let weights: Vec<f64> = (0..SyntheticBracket::BANDS)
                .map(|k| (1.0 - (d - k as f64).abs()).max(0.0))
                .collect();
            let total: f64 = weights.iter().sum();
            for c in 0..3 {
                let i = (y * w + x) * 3 + c;
                let v: f64 = weights
                    .iter()
                    .zip(&frames.0)
                    .map(|(wt, f)| wt * u16_to_f32(f.data[i]) as f64)
                    .sum::<f64>()
                    / total;
                let want = (v * 65535.0).round().clamp(0.0, 65535.0) as i64;
                let diff = (out.data[i] as i64 - want).abs();
                equal += (diff == 0) as usize;
                worst = worst.max(diff);
            }
        }
    }
    let share = equal as f64 / (w * h * 3) as f64;
    eprintln!(
        "float reference: {:.4}% equal, worst {worst} LSB",
        share * 100.0
    );
    assert!(share >= 0.999, "only {share} equal");
    assert!(worst <= 1, "worst difference {worst} LSB");
}

#[test]
fn depth_map_is_strip_size_invariant() {
    let size = stacker_core::image::Size {
        width: 301,
        height: 203,
    };
    let small = build_stack(&SyntheticBracket::spec(size, 4));
    let frames = StackFrames::of(&small);
    let reference = fuse(&DepthMap::default(), &frames, size);
    for rows in [2u32, 16, 50, 128] {
        let map = DepthMap {
            strip_rows: rows,
            ..DepthMap::default()
        };
        assert_eq!(fuse(&map, &frames, size), reference, "strip rows {rows}");
    }
    // The fusion is not trivial: it differs from every single input frame.
    assert!(frames.0.iter().all(|f| **f != reference));
}

#[test]
fn depth_map_stops_on_cancel() {
    let frames = StackFrames::of(SyntheticBracket::stack());
    let map = DepthMap::default();
    // Cancelled before the start: nothing is produced.
    let token = CancelToken::new();
    token.cancel();
    assert!(matches!(
        map.fuse(&frames, SyntheticBracket::SIZE, &quiet, &token),
        Err(Error::Cancelled)
    ));
    // Cancelled after the first frame operation: stops before finishing.
    let token = CancelToken::new();
    let events = Mutex::new(Vec::new());
    let sink = |p: Progress| {
        events.lock().unwrap().push(p);
        token.cancel();
    };
    assert!(matches!(
        map.fuse(&frames, SyntheticBracket::SIZE, &sink, &token),
        Err(Error::Cancelled)
    ));
    let events = events.into_inner().unwrap();
    assert_eq!(events, vec![Progress::new(1, 2 * SyntheticBracket::BANDS)]);
}

#[test]
fn depth_map_has_no_seam_at_band_boundaries() {
    let (near, far) = FusionRun::seam_errors(
        fused_default(),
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
