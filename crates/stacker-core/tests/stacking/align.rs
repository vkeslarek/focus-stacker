//! Alignment of synthetic stacks with known geometry (STK-02).

use stacker_core::Error;
use stacker_core::align::model::{Point, Transform, TransformMode};
use stacker_core::align::{StackAligner, WorkResolution};
use stacker_core::image::Size;
use stacker_core::io::metadata::{FileKind, FrameMetadata, TimeSource};
use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::stack::settings::AlignParameters;
use stacker_core::testkit::scene::Scene;
use stacker_core::testkit::synthetic::{
    BandLayout, ImageMetrics, RandomTransforms, StackDescription, SyntheticStack,
};
use std::sync::Arc;

/// Helpers to align the synthetic stacks of these tests and compare with the true geometry.
struct AlignedStack;

impl AlignedStack {
    /// The sources as frame sources, in order.
    fn frame_sources(sources: &[MemorySource]) -> Vec<&dyn FrameSource> {
        sources
            .iter()
            .map(|source| source as &dyn FrameSource)
            .collect()
    }

    /// A progress sink that ignores every event.
    fn ignore(_: Progress) {}

    /// Truth for frame `frame_index` relative to reference `reference`: reference pixel to frame
    /// pixel.
    fn relative(truth: &[Transform], frame_index: usize, reference: usize) -> Transform {
        truth[frame_index].compose(&truth[reference].inverse())
    }
}

/// Similarities of up to 5% scale, 1 degree and 12 px are recovered to half a pixel.
#[test]
fn similarity_recovery_within_half_pixel() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    // The user ordered light tests that validate the algorithm, not scale:
    // 480 x 320 and 6 frames instead of 2000 x 1333 and 8. The shift range
    // scales with the width (50 px of 2000 is 12 px of 480); scale and
    // rotation keep their STK-02 AC 7 ranges. The half-pixel bound is kept.
    let size = SyntheticStack::SMALL_SIZE;
    let frame_count = 6;
    let stack = SyntheticStack::build(&StackDescription {
        size,
        frames: frame_count,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms: RandomTransforms::similarities(frame_count, 2024, 1.0..=1.05, 1.0, 12.0, size),
        seed: 77,
    });
    let alignment = StackAligner::align(
        &AlignedStack::frame_sources(&stack.frames),
        TransformMode::Similarity,
        WorkResolution::Full,
        &AlignedStack::ignore,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(alignment.transforms.len(), frame_count);
    for (frame_index, transform) in alignment.transforms.iter().enumerate() {
        let want = AlignedStack::relative(&stack.true_transforms, frame_index, alignment.reference);
        let error = ImageMetrics::corner_error(transform, &want, size);
        assert!(error <= 0.5, "frame {frame_index}: corner error {error} px");
    }
    // The reference has the narrowest field of view: the largest true scale.
    let widest_zoom = (0..frame_count)
        .max_by(|&first, &second| {
            let scale_of = |index: usize| stack.true_transforms[index].decompose().0;
            scale_of(first).total_cmp(&scale_of(second))
        })
        .unwrap();
    assert_eq!(alignment.reference, widest_zoom);
}

/// Each alignment mode returns the matrix shape of that mode, the reference is the identity, and the crop lies inside every frame (STK-02).
#[test]
fn each_frame_gets_transform_of_chosen_mode() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    // 480 x 320 instead of 1000 x 667 (light tests): the rule is about the
    // shape of each mode's matrix, not about scale. The shift scales with it.
    let size = Size {
        width: 480,
        height: 320,
    };
    let frame_count = 4;
    let stack = SyntheticStack::build(&StackDescription {
        size,
        frames: frame_count,
        bands: BandLayout::Vertical,
        blur_sigma_per_step: 0.6,
        transforms: RandomTransforms::similarities(frame_count, 9, 1.0..=1.01, 0.2, 5.0, size),
        seed: 5,
    });
    for mode in [
        TransformMode::Reposition,
        TransformMode::ScaleTranslation,
        TransformMode::Similarity,
        TransformMode::Perspective,
    ] {
        let alignment = StackAligner::align(
            &AlignedStack::frame_sources(&stack.frames),
            mode,
            WorkResolution::Full,
            &AlignedStack::ignore,
            &CancelToken::new(),
        )
        .unwrap();
        assert_eq!(alignment.transforms.len(), frame_count, "{mode:?}");
        assert!(alignment.reference < frame_count);
        let id = Transform::identity();
        for (actual, identity_value) in alignment.transforms[alignment.reference]
            .0
            .iter()
            .flatten()
            .zip(id.0.iter().flatten())
        {
            assert!(
                (actual - identity_value).abs() < 1e-9,
                "{mode:?}: reference is not the identity"
            );
        }
        for transform in &alignment.transforms {
            let matrix = &transform.0;
            match mode {
                TransformMode::Reposition => {
                    assert!(
                        (matrix[0][0] - 1.0).abs() < 1e-12 && (matrix[1][1] - 1.0).abs() < 1e-12
                    );
                    assert!(matrix[0][1].abs() < 1e-12 && matrix[1][0].abs() < 1e-12);
                }
                TransformMode::ScaleTranslation => {
                    assert!((matrix[0][0] - matrix[1][1]).abs() < 1e-12);
                    assert!(matrix[0][1].abs() < 1e-12 && matrix[1][0].abs() < 1e-12);
                }
                TransformMode::Similarity => {
                    assert!((matrix[0][0] - matrix[1][1]).abs() < 1e-12);
                    assert!((matrix[0][1] + matrix[1][0]).abs() < 1e-12);
                }
                _ => assert!(matrix.iter().flatten().all(|value| value.is_finite())),
            }
            if mode != TransformMode::Perspective {
                assert_eq!(matrix[2], [0.0, 0.0, 1.0], "{mode:?}");
            }
        }
        // The crop lies inside every frame.
        let crop = alignment.crop;
        for transform in &alignment.transforms {
            for (x, y) in [
                (crop.x as f64, crop.y as f64),
                ((crop.x + crop.width) as f64, (crop.y + crop.height) as f64),
            ] {
                let point = transform.apply(Point::new(x, y));
                assert!(point.x >= -1e-6 && point.y >= -1e-6, "{mode:?}");
                assert!(
                    point.x <= size.width as f64 + 1e-6 && point.y <= size.height as f64 + 1e-6
                );
            }
        }
    }
}

/// Frames of two different pixel sizes align to within one pixel, and the alignment reports each frame size (STK-02).
#[test]
fn frames_of_different_pixel_dimensions_align() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let scene = Scene::new(31);
    // Light tests: 480 x 320 and 384 x 256 (the same 0.8 ratio) instead of
    // 2000 x 1333 and 1600 x 1066, 4 frames instead of 6, shift scaled to 10 px.
    let big = SyntheticStack::SMALL_SIZE;
    let small = Size {
        width: 384,
        height: 256,
    };
    let similarities = RandomTransforms::similarities(4, 4, 1.0..=1.04, 0.8, 10.0, big);
    let shrink = Transform::similarity(0.8, 0.0, 0.0, 0.0);
    let (mut sources, mut truth, mut sizes) = (Vec::new(), Vec::new(), Vec::new());
    for (frame_index, similarity) in similarities.iter().enumerate() {
        let (size, transform) = if frame_index % 2 == 0 {
            (big, *similarity)
        } else {
            (small, shrink.compose(similarity))
        };
        sources.push(MemorySource {
            name: format!("mixed_{frame_index}.tif"),
            metadata: FrameMetadata {
                kind: FileKind::Raster,
                capture_time: 1_000_000 + frame_index as i64,
                time_source: TimeSource::Exif,
                camera: "Synthetic camera".into(),
                lens: "Synthetic lens".into(),
                focal_length_millimetres: 50.0,
                width: size.width,
                height: size.height,
            },
            image: Arc::new(Scene::render(&scene, size, &transform)),
        });
        truth.push(transform);
        sizes.push(size);
    }
    let alignment = StackAligner::align(
        &AlignedStack::frame_sources(&sources),
        TransformMode::Similarity,
        WorkResolution::Full,
        &AlignedStack::ignore,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(alignment.sizes, sizes);
    for frame_index in 0..4 {
        let want = AlignedStack::relative(&truth, frame_index, alignment.reference);
        let error = ImageMetrics::corner_error(
            &alignment.transforms[frame_index],
            &want,
            sizes[alignment.reference],
        );
        assert!(error <= 1.0, "frame {frame_index}: corner error {error} px");
    }
}

/// Alignment stops with `Error::Cancelled` when the token is cancelled before the first frame and when the progress sink cancels it after the first.
#[test]
fn align_stack_stops_on_cancel() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let size = Size {
        width: 400,
        height: 300,
    };
    let stack = SyntheticStack::build(&StackDescription {
        size,
        frames: 5,
        bands: BandLayout::Horizontal,
        blur_sigma_per_step: 0.5,
        transforms: RandomTransforms::similarities(5, 1, 1.0..=1.02, 0.3, 5.0, size),
        seed: 2,
    });
    // Cancelled before the first frame.
    let token = CancelToken::new();
    token.cancel();
    let result = StackAligner::align(
        &AlignedStack::frame_sources(&stack.frames),
        TransformMode::Similarity,
        WorkResolution::Full,
        &AlignedStack::ignore,
        &token,
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    // Cancelled by the progress sink after the first frame: the rest is not done.
    let token = CancelToken::new();
    let seen = std::sync::atomic::AtomicUsize::new(0);
    let stopper = token.clone();
    let sink = |progress: Progress| {
        seen.store(progress.done, std::sync::atomic::Ordering::SeqCst);
        if progress.done == 1 {
            stopper.cancel();
        }
    };
    let result = StackAligner::align(
        &AlignedStack::frame_sources(&stack.frames),
        TransformMode::Similarity,
        WorkResolution::Full,
        &sink,
        &token,
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// Aligning the links in parallel gives the same reference, crop and matrices, to 1e-9, as aligning them one by one.
#[test]
fn parallel_links_match_serial_links() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    // Light tests: 480 x 320 and 4 frames (three links, as many as the
    // parallel run uses) instead of 1000 x 667 and 6; the shift scales too.
    let size = Size {
        width: 480,
        height: 320,
    };
    let frame_count = 4;
    let stack = SyntheticStack::build(&StackDescription {
        size,
        frames: frame_count,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms: RandomTransforms::similarities(frame_count, 31, 1.0..=1.03, 0.5, 10.0, size),
        seed: 5,
    });
    let run = |parameters: &AlignParameters| {
        StackAligner::align_with(
            &AlignedStack::frame_sources(&stack.frames),
            TransformMode::Similarity,
            WorkResolution::Full,
            parameters,
            &AlignedStack::ignore,
            &CancelToken::new(),
        )
        .unwrap()
    };
    let serial = run(&AlignParameters {
        parallel_links: 1,
        ..AlignParameters::default()
    });
    let parallel = run(&AlignParameters {
        parallel_links: 3,
        ..AlignParameters::default()
    });
    assert_eq!(serial.reference, parallel.reference);
    for (serial_transform, parallel_transform) in serial.transforms.iter().zip(&parallel.transforms)
    {
        for row in 0..3 {
            for column in 0..3 {
                assert!(
                    (serial_transform.0[row][column] - parallel_transform.0[row][column]).abs()
                        <= 1e-9,
                    "{serial_transform:?} vs {parallel_transform:?}"
                );
            }
        }
    }
    assert_eq!(serial.crop, parallel.crop);
}
