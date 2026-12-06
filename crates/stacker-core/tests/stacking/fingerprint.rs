//! Output fingerprints (KEEP-01): the synthetic pipeline's results are hashed and the hashes are
//! written down, so a refactor that moves numeric code can prove it left the outputs byte
//! identical. Each literal was produced by two runs with equal hashes and is never rewritten by a
//! later task; a stage that differs between two runs is not pinned.

use stacker_core::align::model::TransformMode;
use stacker_core::align::{StackAligner, WorkResolution};
use stacker_core::image::Rgb16;
use stacker_core::io::raster::RasterDecoder;
use stacker_core::io::source::FrameSource;
use stacker_core::jobs::{CancelToken, EventSink, Progress};
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::{GroupEvent, GroupJob, GroupPipeline};
use stacker_core::stack::settings::{MethodChoice, StackSettings};
use stacker_core::testkit::heavy::HeavyTest;
use stacker_core::testkit::synthetic::{Drift, SyntheticStack};
use stacker_core_fixtures::TemporaryFolder;

/// A 64-bit FNV-1a hash.
struct Fnv1a(u64);

impl Fnv1a {
    /// The hash of nothing yet.
    fn new() -> Self {
        Fnv1a(0xcbf2_9ce4_8422_2325)
    }

    /// Mixes `bytes` into the hash.
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// The hash of an image: its size, then its samples as little-endian bytes.
    fn of_image(image: &Rgb16) -> u64 {
        let mut hash = Fnv1a::new();
        hash.write(&image.width.to_le_bytes());
        hash.write(&image.height.to_le_bytes());
        for sample in &image.data {
            hash.write(&sample.to_le_bytes());
        }
        hash.0
    }
}

/// An event sink that drops every event.
struct Silent;

impl EventSink<GroupEvent> for Silent {
    fn send(&self, _event: GroupEvent) {}
}

/// The synthetic stack the fingerprints run on.
struct FingerprintStack;

impl FingerprintStack {
    /// Four frames that drift from one to the next, so the crop is smaller than the frame.
    fn frames() -> SyntheticStack {
        SyntheticStack::drifting(&Drift::standard(SyntheticStack::SMALL_SIZE, 4, 11))
    }

    /// The whole per-group pipeline with `method`, and the written TIFF decoded back.
    fn stacked(method: MethodChoice) -> Rgb16 {
        let folder = TemporaryFolder::create(match method {
            MethodChoice::DepthMap => "fingerprint_depth_map",
            MethodChoice::Pyramid => "fingerprint_pyramid",
        });
        let paths = TemporaryFolder::write_group_files(&Self::frames(), &folder, "synth_", 1_000);
        let job = GroupJob {
            group: GroupId(1),
            name: "Group 1".into(),
            directory: folder.clone(),
            frames: TemporaryFolder::file_sources(&paths),
        };
        let settings = StackSettings {
            method,
            ..StackSettings::default()
        };
        let output = GroupPipeline::process(&job, &settings, &Silent, &CancelToken::new())
            .expect("the group is stacked");
        RasterDecoder::decode(&output).expect("the output decodes")
    }
}

/// The depth-map pipeline's output is the one written at the baseline.
#[test]
fn depth_map_output_matches_the_baseline() {
    let _heavy = HeavyTest::begin();
    let hash = Fnv1a::of_image(&FingerprintStack::stacked(MethodChoice::DepthMap));
    assert_eq!(hash, 2318721947628040323);
}

/// The pyramid pipeline's output is the one written at the baseline.
#[test]
fn pyramid_output_matches_the_baseline() {
    let _heavy = HeavyTest::begin();
    let hash = Fnv1a::of_image(&FingerprintStack::stacked(MethodChoice::Pyramid));
    assert_eq!(hash, 5445277785142119674);
}

/// The transforms, the reference and the crop of the Similarity alignment are the ones written at
/// the baseline.
#[test]
fn alignment_transforms_match_the_baseline() {
    let _heavy = HeavyTest::begin();
    let stack = FingerprintStack::frames();
    let sources: Vec<&dyn FrameSource> = stack
        .frames
        .iter()
        .map(|frame| frame as &dyn FrameSource)
        .collect();
    let quiet = |_: Progress| {};
    let alignment = StackAligner::align(
        &sources,
        TransformMode::Similarity,
        WorkResolution::Full,
        &quiet,
        &CancelToken::new(),
    )
    .expect("the stack aligns");
    let mut hash = Fnv1a::new();
    hash.write(&(alignment.reference as u64).to_le_bytes());
    for transform in &alignment.transforms {
        for row in &transform.0 {
            for value in row {
                hash.write(&value.to_bits().to_le_bytes());
            }
        }
    }
    for edge in [
        alignment.crop.x,
        alignment.crop.y,
        alignment.crop.width,
        alignment.crop.height,
    ] {
        hash.write(&edge.to_le_bytes());
    }
    assert_eq!(hash.0, 3509624550577307568);
}
