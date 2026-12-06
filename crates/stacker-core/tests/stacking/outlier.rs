//! Outlier detection on synthetic data (OUT-01), through the path processing
//! takes: frame cache, full-resolution alignment, `OutlierAnalysis::run`.

use stacker_core::Error;
use stacker_core::align::features::FeatureDetector;
use stacker_core::align::model::Transform;
use stacker_core::image::{Plane, Rgb16, Size};
use stacker_core::io::metadata::FrameMetadata;
use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::CancelToken;
use stacker_core::outlier::classify::FrameClass;
use stacker_core::outlier::tiles::TileResiduals;
use stacker_core::outlier::{GroupAnalysis, Level, Metric, MetricValue};
use stacker_core::testkit::fabricate::Displacement;
use stacker_core::testkit::scene::Scene;
use stacker_core::testkit::synthetic::{Drift, SyntheticStack};
use stacker_core_fixtures::ClassificationRun;
use std::sync::Arc;

/// The sizes, stacks and checks the outlier tests share.
struct OutlierStack;

impl OutlierStack {
    /// The size of the frames of most tests. The user ordered light tests that validate the
    /// algorithm on small data, not scale or memory (those stay in the `real_*` targets): 480 x
    /// 320 instead of 2000 x 1333. Frames below the 2000 px analysis scale are analysed at
    /// native size, so a pixel threshold means the same pixels as in the frame.
    const SIZE: Size = SyntheticStack::SMALL_SIZE;

    /// The frame size of the displaced-region tests. The tile metric measures residuals per
    /// tile of one sixteenth of the width, and a tile narrower than about 60 px cannot see a
    /// displaced region: probed at 640 x 427 the largest coherent cluster stays under 1% of
    /// the tiles (the rule needs 4%); at 960 x 540 it is 5% to 7% for shifts of 8 to 12 px. So
    /// the tests of the displaced-region rule, and only they, use this size, with a shift of
    /// 10 px (above the 6 px tile limit).
    const DISPLACED_SIZE: Size = Size {
        width: 960,
        height: 540,
    };

    /// How far the displaced region moves, in pixels.
    const DISPLACEMENT_PIXELS: i32 = 10;

    /// How many frames the clean stack has.
    const FRAMES: usize = 6;

    /// The index of the frame the tests replace in the clean stack.
    const BAD: usize = 3;

    /// The value of `metric` among `values`; fails when it is missing.
    fn metric_value(values: &[MetricValue], metric: Metric) -> MetricValue {
        *values.iter().find(|value| value.metric == metric).unwrap()
    }

    /// A clean stack: focus bands, and similarities that drift from frame to frame within the
    /// ranges of STK-02 AC 7 (scale 1.00-1.05, rotation up to 1 degree, shift up to 2.5% of
    /// the width, as 50 px at 2000 px width).
    fn clean_stack() -> Vec<MemorySource> {
        SyntheticStack::drifting(&Drift::widest(Self::SIZE, Self::FRAMES)).frames
    }

    /// Replaces the image of frame `index`.
    fn replace_frame(frames: &mut [MemorySource], index: usize, image: Rgb16) {
        frames[index].image = Arc::new(image);
    }

    /// The class of every frame of `analysis`, in order.
    fn classes(analysis: &GroupAnalysis) -> Vec<FrameClass> {
        analysis.frames.iter().map(|frame| frame.class).collect()
    }

    /// Asserts that `bad` is the only excluded frame and that it has a deciding metric.
    fn only_bad_excluded(analysis: &GroupAnalysis, bad: usize) {
        let excluded: Vec<usize> = (0..analysis.frames.len())
            .filter(|&index| analysis.frames[index].class == FrameClass::Excluded)
            .collect();
        assert_eq!(excluded, vec![bad], "classes {:?}", Self::classes(analysis));
        assert!(!analysis.frames[bad].deciding.is_empty());
    }
}

/// The tile residuals of a frame and a blurred copy of it, which are aligned, are all Ok and the median residual stays under 0.1 (OUT-01).
#[test]
fn tile_residuals_are_ok_for_aligned_pair() {
    let image = Scene::render(
        &Scene::new(8),
        OutlierStack::DISPLACED_SIZE,
        &Transform::identity(),
    );
    let luma = FeatureDetector::luminance(&image);
    // Same content with a different focus: still aligned.
    let values = TileResiduals::of(&luma, &luma.gaussian_blur(1.5)).unwrap();
    assert_eq!(values.len(), 3);
    for value in &values {
        assert_eq!(value.level, Level::Ok, "{value:?}");
    }
    assert!(OutlierStack::metric_value(&values, Metric::TileMedianResidual).value < 0.1);
}

/// A region displaced by 10 px makes the coherent-cluster metric exclude the frame (OUT-01).
#[test]
fn tile_residuals_flag_displaced_region() {
    let image = Scene::render(
        &Scene::new(8),
        OutlierStack::DISPLACED_SIZE,
        &Transform::identity(),
    );
    let first = FeatureDetector::luminance(&image);
    let second = FeatureDetector::luminance(&Displacement::region(
        &image,
        0.10,
        OutlierStack::DISPLACEMENT_PIXELS,
        0,
    ));
    let values = TileResiduals::of(&first, &second).unwrap();
    let fraction = OutlierStack::metric_value(&values, Metric::TileCoherentCluster);
    eprintln!("synthetic cluster {}", fraction.value);
    assert_eq!(fraction.level, Level::Exclude, "{values:?}");
}

/// Tiles without texture are not measured: noise on a flat half gives an outlier fraction of 0, and two flat planes give no metric at all (OUT-01).
#[test]
fn textureless_tiles_are_not_counted() {
    let image = Scene::render(
        &Scene::new(8),
        OutlierStack::DISPLACED_SIZE,
        &Transform::identity(),
    );
    let mut first = FeatureDetector::luminance(&image);
    let width = first.width as usize;
    // The left half is flat; each side carries its own faint noise that
    // would read as large random shifts if the tiles were measured.
    let noise = |index: usize, salt: u32| {
        ((index as u32 ^ salt).wrapping_mul(2_654_435_761) >> 16) as f32 / 65536.0 * 1e-3
    };
    let mut second = first.clone();
    for y in 0..first.height as usize {
        for x in 0..width / 2 {
            let index = y * width + x;
            first.data[index] = 0.5 + noise(index, 1);
            second.data[index] = 0.5 + noise(index, 2);
        }
    }
    let values = TileResiduals::of(&first, &second).unwrap();
    assert_eq!(values.len(), 3);
    assert_eq!(
        OutlierStack::metric_value(&values, Metric::TileOutlierFraction).value,
        0.0,
        "{values:?}"
    );
    assert_eq!(
        OutlierStack::metric_value(&values, Metric::TileOutlierFraction).level,
        Level::Ok
    );
    // Nothing to measure at all: no value.
    let flat = Plane::new(
        OutlierStack::DISPLACED_SIZE.width,
        OutlierStack::DISPLACED_SIZE.height,
        vec![
            0.5;
            (OutlierStack::DISPLACED_SIZE.width * OutlierStack::DISPLACED_SIZE.height) as usize
        ],
    )
    .unwrap();
    assert!(TileResiduals::of(&flat, &flat).unwrap().is_empty());
}

/// Every frame of a clean stack is classified, with at least one geometric, one photometric and one tile metric on its links (OUT-01).
#[test]
fn every_frame_classified_with_three_metric_families() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let analysis = ClassificationRun::analyze(&OutlierStack::clean_stack());
    assert_eq!(analysis.frames.len(), OutlierStack::FRAMES);
    let geometric = |metric: Metric| {
        matches!(
            metric,
            Metric::Inliers | Metric::InlierRatio | Metric::Scale | Metric::Rotation
        )
    };
    let photometric = |metric: Metric| matches!(metric, Metric::Zncc | Metric::GradientOrientation);
    let tile = |metric: Metric| {
        matches!(
            metric,
            Metric::TileMedianResidual | Metric::TileOutlierFraction | Metric::TileCoherentCluster
        )
    };
    for frame_index in 0..OutlierStack::FRAMES {
        let metrics: Vec<Metric> = analysis
            .links
            .iter()
            .filter(|link| link.from == frame_index || link.to == frame_index)
            .flat_map(|link| link.metrics.iter().map(|value| value.metric))
            .collect();
        assert!(
            metrics.iter().any(|&metric| geometric(metric)),
            "frame {frame_index}"
        );
        assert!(
            metrics.iter().any(|&metric| photometric(metric)),
            "frame {frame_index}"
        );
        assert!(
            metrics.iter().any(|&metric| tile(metric)),
            "frame {frame_index}"
        );
    }
}

/// A frame with a displaced region is the only one excluded, through the path processing takes (OUT-01).
#[test]
fn displaced_region_frame_is_excluded() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    // Four frames instead of six (light tests); the displaced one has a good
    // neighbour on each side, and the skip link between those attributes it.
    let mut frames =
        SyntheticStack::drifting(&Drift::widest(OutlierStack::DISPLACED_SIZE, 4)).frames;
    let moved = Displacement::region(&frames[2].image, 0.10, OutlierStack::DISPLACEMENT_PIXELS, 0);
    OutlierStack::replace_frame(&mut frames, 2, moved);
    OutlierStack::only_bad_excluded(&ClassificationRun::analyze(&frames), 2);
}

/// A frame that shows another scene is the only one excluded (OUT-01).
#[test]
fn different_scene_frame_is_excluded() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let mut frames = OutlierStack::clean_stack();
    let other = Scene::render(&Scene::new(404), OutlierStack::SIZE, &Transform::identity());
    OutlierStack::replace_frame(&mut frames, OutlierStack::BAD, other);
    OutlierStack::only_bad_excluded(&ClassificationRun::analyze(&frames), OutlierStack::BAD);
}

/// Every frame of a clean drifting stack is included and none has a deciding metric (OUT-01).
#[test]
fn clean_stack_is_all_included() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let analysis = ClassificationRun::analyze(&OutlierStack::clean_stack());
    assert_eq!(
        OutlierStack::classes(&analysis),
        vec![FrameClass::Included; OutlierStack::FRAMES],
        "{:?}",
        analysis.links
    );
    assert!(
        analysis
            .frames
            .iter()
            .all(|frame| frame.deciding.is_empty())
    );
}

/// A frame source that fails to read its metadata and to decode, with the given LibRaw message.
struct Undecodable(&'static str);

impl FrameSource for Undecodable {
    fn name(&self) -> &str {
        "broken.CR3"
    }

    fn metadata(&self) -> stacker_core::Result<FrameMetadata> {
        Err(Error::Raw(self.0.into()))
    }

    fn decode(&self, _half_size: bool) -> stacker_core::Result<Rgb16> {
        Err(Error::Raw(self.0.into()))
    }
}

/// A frame that cannot be decoded is excluded with the decoder message, and the others are compared across the gap and stay included (OUT-01).
#[test]
fn undecodable_frame_is_excluded_with_decoder_message() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let frames = OutlierStack::clean_stack();
    let broken = Arc::new(Undecodable("Corrupt CR3: unexpected end of file"));
    let mut sources = ClassificationRun::shared(&frames);
    sources.insert(2, broken);
    let analysis = ClassificationRun::classify(sources, &CancelToken::new()).unwrap();
    assert_eq!(analysis.frames.len(), OutlierStack::FRAMES + 1);
    assert_eq!(analysis.frames[2].class, FrameClass::Excluded);
    let message = analysis.frames[2].decode_error.as_deref().unwrap();
    assert!(
        message.contains("Corrupt CR3: unexpected end of file"),
        "{message}"
    );
    // The others are compared across the gap and stay included.
    for (frame_index, frame) in analysis
        .frames
        .iter()
        .enumerate()
        .filter(|(frame_index, _)| *frame_index != 2)
    {
        assert_eq!(frame.class, FrameClass::Included, "frame {frame_index}");
        assert!(frame.decode_error.is_none());
    }
}

/// Classification stops with `Error::Cancelled` when the token is cancelled before it starts (OUT-01).
#[test]
fn classification_stops_on_cancel() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let frames = OutlierStack::clean_stack();
    let token = CancelToken::new();
    token.cancel();
    let result = ClassificationRun::classify(ClassificationRun::shared(&frames), &token);
    assert!(matches!(result, Err(Error::Cancelled)));
}
