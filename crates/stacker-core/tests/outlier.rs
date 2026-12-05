//! Outlier detection on synthetic data (OUT-01), through the path processing
//! takes: frame cache, full-resolution alignment, `classify_aligned`.

use stacker_core::Error;
use stacker_core::align::features::luminance;
use stacker_core::align::model::Transform;
use stacker_core::filter::gaussian_blur;
use stacker_core::image::{Plane, Rgb16, Size};
use stacker_core::io::meta::FrameMeta;
use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::CancelToken;
use stacker_core::library::GroupId;
use stacker_core::outlier::classify::FrameClass;
use stacker_core::outlier::tiles::tile_residuals;
use stacker_core::outlier::{GroupAnalysis, Level, Metric, MetricValue};
use stacker_core::stack::pipeline::{GroupJob, classify_group};
use stacker_core::stack::settings::StackSettings;
use stacker_core::testkit::fabricate::displace_region;
use stacker_core::testkit::scene::{Scene, render};
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack};
use std::path::PathBuf;
use std::sync::Arc;

// The user ordered light tests that validate the algorithm on small data, not
// scale or memory (those stay in the `real_*` targets): 480 x 320 instead of
// 2000 x 1333. Frames below the 2000 px analysis scale are analysed at native
// size, so a pixel threshold means the same pixels as in the frame.
const SIZE: Size = SynthStack::SMALL_SIZE;

// The tile metric measures residuals per tile of one sixteenth of the width,
// and a tile narrower than about 60 px cannot see a displaced region: probed
// at 640 x 427 the largest coherent cluster stays under 1% of the tiles (the
// rule needs 4%); at 960 x 540 it is 5% to 7% for shifts of 8 to 12 px. So the
// tests of the displaced-region rule, and only they, use this size, with a
// shift of 10 px (above the 6 px tile limit).
/// The frame size of the displaced-region tests.
const DISPLACED_SIZE: Size = Size {
    width: 960,
    height: 540,
};
/// How far the displaced region moves, in pixels.
const DISPLACEMENT_PX: i32 = 10;

fn get(v: &[MetricValue], m: Metric) -> MetricValue {
    *v.iter().find(|x| x.metric == m).unwrap()
}

#[test]
fn tile_residuals_are_ok_for_aligned_pair() {
    let img = render(&Scene::new(8), DISPLACED_SIZE, &Transform::identity());
    let a = luminance(&img);
    // Same content with a different focus: still aligned.
    let v = tile_residuals(&a, &gaussian_blur(&a, 1.5)).unwrap();
    assert_eq!(v.len(), 3);
    for m in &v {
        assert_eq!(m.level, Level::Ok, "{m:?}");
    }
    assert!(get(&v, Metric::TileMedianResidual).value < 0.1);
}

#[test]
fn tile_residuals_flag_displaced_region() {
    let img = render(&Scene::new(8), DISPLACED_SIZE, &Transform::identity());
    let a = luminance(&img);
    let b = luminance(&displace_region(&img, 0.10, DISPLACEMENT_PX, 0));
    let v = tile_residuals(&a, &b).unwrap();
    let fraction = get(&v, Metric::TileCoherentCluster);
    eprintln!("synthetic cluster {}", fraction.value);
    assert_eq!(fraction.level, Level::Exclude, "{v:?}");
}

#[test]
fn textureless_tiles_are_not_counted() {
    let img = render(&Scene::new(8), DISPLACED_SIZE, &Transform::identity());
    let mut a = luminance(&img);
    let w = a.width as usize;
    // The left half is flat; each side carries its own faint noise that
    // would read as large random shifts if the tiles were measured.
    let noise = |i: usize, salt: u32| {
        ((i as u32 ^ salt).wrapping_mul(2_654_435_761) >> 16) as f32 / 65536.0 * 1e-3
    };
    let mut b = a.clone();
    for y in 0..a.height as usize {
        for x in 0..w / 2 {
            let i = y * w + x;
            a.data[i] = 0.5 + noise(i, 1);
            b.data[i] = 0.5 + noise(i, 2);
        }
    }
    let v = tile_residuals(&a, &b).unwrap();
    assert_eq!(v.len(), 3);
    assert_eq!(get(&v, Metric::TileOutlierFraction).value, 0.0, "{v:?}");
    assert_eq!(get(&v, Metric::TileOutlierFraction).level, Level::Ok);
    // Nothing to measure at all: no value.
    let flat = Plane::new(
        DISPLACED_SIZE.width,
        DISPLACED_SIZE.height,
        vec![0.5; (DISPLACED_SIZE.width * DISPLACED_SIZE.height) as usize],
    )
    .unwrap();
    assert!(tile_residuals(&flat, &flat).unwrap().is_empty());
}

const FRAMES: usize = 6;
const BAD: usize = 3;

/// A clean stack: focus bands, and similarities that drift from frame to
/// frame within the ranges of STK-02 AC 7 (scale 1.00-1.05, rotation up to
/// 1 degree, shift up to 2.5% of the width, as 50 px at 2000 px width).
fn clean_stack() -> Vec<MemorySource> {
    DriftingFrames {
        size: SIZE,
        count: FRAMES,
    }
    .build()
}

/// The frames of a drifting stack, as described for [`clean_stack`].
struct DriftingFrames {
    /// The size of every frame.
    size: Size,
    /// How many frames drift.
    count: usize,
}

impl DriftingFrames {
    /// The frames: each one drifts a fixed step from the one before it (the
    /// step of the six-frame stack), so fewer frames drift less in total.
    fn build(&self) -> Vec<MemorySource> {
        let (w, h) = (self.size.width as f64, self.size.height as f64);
        let centre = Transform::translation(w / 2.0, h / 2.0);
        let transforms = (0..self.count)
            .map(|k| {
                let f = k as f64 / 5.0;
                Transform::translation(0.025 * w * f, -0.03 * h * f)
                    .compose(&centre)
                    .compose(&Transform::similarity(
                        1.0 + 0.05 * f,
                        (1.0 * f).to_radians(),
                        0.0,
                        0.0,
                    ))
                    .compose(&centre.inverse())
            })
            .collect();
        build_stack(&StackSpec {
            size: self.size,
            frames: self.count,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 0.8,
            transforms,
            seed: 5,
        })
        .frames
    }
}

fn replace_frame(frames: &mut [MemorySource], k: usize, image: Rgb16) {
    frames[k].image = Arc::new(image);
}

fn shared(frames: &[MemorySource]) -> Vec<Arc<dyn FrameSource>> {
    frames
        .iter()
        .map(|f| {
            Arc::new(MemorySource {
                name: f.name.clone(),
                meta: f.meta.clone(),
                image: f.image.clone(),
            }) as Arc<dyn FrameSource>
        })
        .collect()
}

fn classify(
    frames: Vec<Arc<dyn FrameSource>>,
    cancel: &CancelToken,
) -> stacker_core::Result<GroupAnalysis> {
    let job = GroupJob {
        group: GroupId(1),
        name: "Group 1".into(),
        dir: PathBuf::new(),
        frames,
    };
    classify_group(&job, &StackSettings::default(), cancel)
}

fn run(frames: &[MemorySource]) -> GroupAnalysis {
    classify(shared(frames), &CancelToken::new()).unwrap()
}

fn classes(a: &GroupAnalysis) -> Vec<FrameClass> {
    a.frames.iter().map(|f| f.class).collect()
}

fn only_bad_excluded(a: &GroupAnalysis, bad: usize) {
    let excluded: Vec<usize> = (0..a.frames.len())
        .filter(|&k| a.frames[k].class == FrameClass::Excluded)
        .collect();
    assert_eq!(excluded, vec![bad], "classes {:?}", classes(a));
    assert!(!a.frames[bad].deciding.is_empty());
}

#[test]
fn every_frame_classified_with_three_metric_families() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let a = run(&clean_stack());
    assert_eq!(a.frames.len(), FRAMES);
    let geometric = |m: Metric| {
        matches!(
            m,
            Metric::Inliers | Metric::InlierRatio | Metric::Scale | Metric::Rotation
        )
    };
    let photometric = |m: Metric| matches!(m, Metric::Zncc | Metric::GradientOrientation);
    let tile = |m: Metric| {
        matches!(
            m,
            Metric::TileMedianResidual | Metric::TileOutlierFraction | Metric::TileCoherentCluster
        )
    };
    for k in 0..FRAMES {
        let metrics: Vec<Metric> = a
            .links
            .iter()
            .filter(|l| l.from == k || l.to == k)
            .flat_map(|l| l.metrics.iter().map(|m| m.metric))
            .collect();
        assert!(metrics.iter().any(|&m| geometric(m)), "frame {k}");
        assert!(metrics.iter().any(|&m| photometric(m)), "frame {k}");
        assert!(metrics.iter().any(|&m| tile(m)), "frame {k}");
    }
}

#[test]
fn displaced_region_frame_is_excluded() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    // Four frames instead of six (light tests); the displaced one has a good
    // neighbour on each side, and the skip link between those attributes it.
    let mut frames = DriftingFrames {
        size: DISPLACED_SIZE,
        count: 4,
    }
    .build();
    let moved = displace_region(&frames[2].image, 0.10, DISPLACEMENT_PX, 0);
    replace_frame(&mut frames, 2, moved);
    only_bad_excluded(&run(&frames), 2);
}

#[test]
fn different_scene_frame_is_excluded() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let mut frames = clean_stack();
    let other = render(&Scene::new(404), SIZE, &Transform::identity());
    replace_frame(&mut frames, BAD, other);
    only_bad_excluded(&run(&frames), BAD);
}

#[test]
fn clean_stack_is_all_included() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let a = run(&clean_stack());
    assert_eq!(
        classes(&a),
        vec![FrameClass::Included; FRAMES],
        "{:?}",
        a.links
    );
    assert!(a.frames.iter().all(|f| f.deciding.is_empty()));
}

struct Undecodable(&'static str);

impl FrameSource for Undecodable {
    fn name(&self) -> &str {
        "broken.CR3"
    }

    fn meta(&self) -> stacker_core::Result<FrameMeta> {
        Err(Error::Raw(self.0.into()))
    }

    fn decode(&self, _half_size: bool) -> stacker_core::Result<Rgb16> {
        Err(Error::Raw(self.0.into()))
    }
}

#[test]
fn undecodable_frame_is_excluded_with_decoder_message() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let frames = clean_stack();
    let broken = Arc::new(Undecodable("Corrupt CR3: unexpected end of file"));
    let mut sources = shared(&frames);
    sources.insert(2, broken);
    let a = classify(sources, &CancelToken::new()).unwrap();
    assert_eq!(a.frames.len(), FRAMES + 1);
    assert_eq!(a.frames[2].class, FrameClass::Excluded);
    let message = a.frames[2].decode_error.as_deref().unwrap();
    assert!(
        message.contains("Corrupt CR3: unexpected end of file"),
        "{message}"
    );
    // The others are compared across the gap and stay included.
    for (k, f) in a.frames.iter().enumerate().filter(|(k, _)| *k != 2) {
        assert_eq!(f.class, FrameClass::Included, "frame {k}");
        assert!(f.decode_error.is_none());
    }
}

#[test]
fn classification_stops_on_cancel() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let frames = clean_stack();
    let token = CancelToken::new();
    token.cancel();
    let r = classify(shared(&frames), &token);
    assert!(matches!(r, Err(Error::Cancelled)));
}
