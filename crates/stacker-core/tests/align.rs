//! Alignment of synthetic stacks with known geometry (STK-02).

use stacker_core::Error;
use stacker_core::align::model::{Point, Transform, TransformMode};
use stacker_core::align::{WorkRes, align_stack, align_stack_with};
use stacker_core::image::Size;
use stacker_core::io::meta::{FileKind, FrameMeta, TimeSource};
use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::stack::settings::AlignParams;
use stacker_core::testkit::scene::{Scene, render};
use stacker_core::testkit::synth::{
    BandLayout, StackSpec, build_stack, corner_error, random_similarities,
};
use std::sync::Arc;

fn refs(sources: &[MemorySource]) -> Vec<&dyn FrameSource> {
    sources.iter().map(|s| s as &dyn FrameSource).collect()
}

fn ignore(_: Progress) {}

/// Truth for frame `k` relative to reference `r`: reference pixel to frame pixel.
fn relative(truth: &[Transform], k: usize, r: usize) -> Transform {
    truth[k].compose(&truth[r].inverse())
}

#[test]
fn similarity_recovery_within_half_pixel_at_2000px() {
    let size = Size {
        width: 2000,
        height: 1333,
    };
    let n = 8;
    let stack = build_stack(&StackSpec {
        size,
        frames: n,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms: random_similarities(n, 2024, 1.0..=1.05, 1.0, 50.0, size),
        seed: 77,
    });
    let al = align_stack(
        &refs(&stack.frames),
        TransformMode::Similarity,
        WorkRes::Full,
        &ignore,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(al.transforms.len(), n);
    for (k, t) in al.transforms.iter().enumerate() {
        let want = relative(&stack.true_transforms, k, al.reference);
        let err = corner_error(t, &want, size);
        assert!(err <= 0.5, "frame {k}: corner error {err} px");
    }
    // The reference has the narrowest field of view: the largest true scale.
    let widest_zoom = (0..n)
        .max_by(|&a, &b| {
            let s = |i: usize| stack.true_transforms[i].decompose().0;
            s(a).total_cmp(&s(b))
        })
        .unwrap();
    assert_eq!(al.reference, widest_zoom);
}

#[test]
fn each_frame_gets_transform_of_chosen_mode() {
    let size = Size {
        width: 1000,
        height: 667,
    };
    let n = 4;
    let stack = build_stack(&StackSpec {
        size,
        frames: n,
        bands: BandLayout::Vertical,
        blur_sigma_per_step: 0.6,
        transforms: random_similarities(n, 9, 1.0..=1.01, 0.2, 10.0, size),
        seed: 5,
    });
    for mode in [
        TransformMode::Reposition,
        TransformMode::ScaleTranslation,
        TransformMode::Similarity,
        TransformMode::Perspective,
    ] {
        let al = align_stack(
            &refs(&stack.frames),
            mode,
            WorkRes::Full,
            &ignore,
            &CancelToken::new(),
        )
        .unwrap();
        assert_eq!(al.transforms.len(), n, "{mode:?}");
        assert!(al.reference < n);
        let id = Transform::identity();
        for (a, b) in al.transforms[al.reference]
            .0
            .iter()
            .flatten()
            .zip(id.0.iter().flatten())
        {
            assert!(
                (a - b).abs() < 1e-9,
                "{mode:?}: reference is not the identity"
            );
        }
        for t in &al.transforms {
            let m = &t.0;
            match mode {
                TransformMode::Reposition => {
                    assert!((m[0][0] - 1.0).abs() < 1e-12 && (m[1][1] - 1.0).abs() < 1e-12);
                    assert!(m[0][1].abs() < 1e-12 && m[1][0].abs() < 1e-12);
                }
                TransformMode::ScaleTranslation => {
                    assert!((m[0][0] - m[1][1]).abs() < 1e-12);
                    assert!(m[0][1].abs() < 1e-12 && m[1][0].abs() < 1e-12);
                }
                TransformMode::Similarity => {
                    assert!((m[0][0] - m[1][1]).abs() < 1e-12);
                    assert!((m[0][1] + m[1][0]).abs() < 1e-12);
                }
                _ => assert!(m.iter().flatten().all(|v| v.is_finite())),
            }
            if mode != TransformMode::Perspective {
                assert_eq!(m[2], [0.0, 0.0, 1.0], "{mode:?}");
            }
        }
        // The crop lies inside every frame.
        let c = al.crop;
        for t in &al.transforms {
            for (x, y) in [
                (c.x as f64, c.y as f64),
                ((c.x + c.width) as f64, (c.y + c.height) as f64),
            ] {
                let p = t.apply(Point::new(x, y));
                assert!(p.x >= -1e-6 && p.y >= -1e-6, "{mode:?}");
                assert!(p.x <= size.width as f64 + 1e-6 && p.y <= size.height as f64 + 1e-6);
            }
        }
    }
}

#[test]
fn frames_of_different_pixel_dimensions_align() {
    let scene = Scene::new(31);
    let big = Size {
        width: 2000,
        height: 1333,
    };
    let small = Size {
        width: 1600,
        height: 1066,
    };
    let sims = random_similarities(6, 4, 1.0..=1.04, 0.8, 40.0, big);
    let shrink = Transform::similarity(0.8, 0.0, 0.0, 0.0);
    let (mut sources, mut truth, mut sizes) = (Vec::new(), Vec::new(), Vec::new());
    for (k, sim) in sims.iter().enumerate() {
        let (size, t) = if k % 2 == 0 {
            (big, *sim)
        } else {
            (small, shrink.compose(sim))
        };
        sources.push(MemorySource {
            name: format!("mixed_{k}.tif"),
            meta: FrameMeta {
                kind: FileKind::Raster,
                capture_time: 1_000_000 + k as i64,
                time_source: TimeSource::Exif,
                camera: "Synthetic camera".into(),
                lens: "Synthetic lens".into(),
                focal_length_mm: 50.0,
                width: size.width,
                height: size.height,
            },
            image: Arc::new(render(&scene, size, &t)),
        });
        truth.push(t);
        sizes.push(size);
    }
    let al = align_stack(
        &refs(&sources),
        TransformMode::Similarity,
        WorkRes::Full,
        &ignore,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(al.sizes, sizes);
    for k in 0..6 {
        let want = relative(&truth, k, al.reference);
        let err = corner_error(&al.transforms[k], &want, sizes[al.reference]);
        assert!(err <= 1.0, "frame {k}: corner error {err} px");
    }
}

#[test]
fn align_stack_stops_on_cancel() {
    let size = Size {
        width: 400,
        height: 300,
    };
    let stack = build_stack(&StackSpec {
        size,
        frames: 5,
        bands: BandLayout::Horizontal,
        blur_sigma_per_step: 0.5,
        transforms: random_similarities(5, 1, 1.0..=1.02, 0.3, 5.0, size),
        seed: 2,
    });
    // Cancelled before the first frame.
    let token = CancelToken::new();
    token.cancel();
    let r = align_stack(
        &refs(&stack.frames),
        TransformMode::Similarity,
        WorkRes::Full,
        &ignore,
        &token,
    );
    assert!(matches!(r, Err(Error::Cancelled)));
    // Cancelled by the progress sink after the first frame: the rest is not done.
    let token = CancelToken::new();
    let seen = std::sync::atomic::AtomicUsize::new(0);
    let t = token.clone();
    let sink = |p: Progress| {
        seen.store(p.done, std::sync::atomic::Ordering::SeqCst);
        if p.done == 1 {
            t.cancel();
        }
    };
    let r = align_stack(
        &refs(&stack.frames),
        TransformMode::Similarity,
        WorkRes::Full,
        &sink,
        &token,
    );
    assert!(matches!(r, Err(Error::Cancelled)));
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[test]
fn parallel_links_match_serial_links() {
    let size = Size {
        width: 1000,
        height: 667,
    };
    let n = 6;
    let stack = build_stack(&StackSpec {
        size,
        frames: n,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms: random_similarities(n, 31, 1.0..=1.03, 0.5, 20.0, size),
        seed: 5,
    });
    let run = |params: &AlignParams| {
        align_stack_with(
            &refs(&stack.frames),
            TransformMode::Similarity,
            WorkRes::Full,
            params,
            &ignore,
            &CancelToken::new(),
        )
        .unwrap()
    };
    let serial = run(&AlignParams {
        parallel_links: 1,
        ..AlignParams::default()
    });
    let parallel = run(&AlignParams {
        parallel_links: 3,
        ..AlignParams::default()
    });
    assert_eq!(serial.reference, parallel.reference);
    for (a, b) in serial.transforms.iter().zip(&parallel.transforms) {
        for r in 0..3 {
            for c in 0..3 {
                assert!((a.0[r][c] - b.0[r][c]).abs() <= 1e-9, "{a:?} vs {b:?}");
            }
        }
    }
    assert_eq!(serial.crop, parallel.crop);
}
