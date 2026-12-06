//! Speed and accuracy of the full-resolution alignment on IMG1 (29 frames,
//! 6024x4020; STK-02 AC 7 and 16, STK-03 AC 14). The CR3 files are reached
//! through a directory of symlinks under the target directory, so every output
//! lands outside `image_tests/`. Fails, never skips, when the files are missing.

#![cfg(target_os = "linux")]

use stacker_core::align::features::FeatureDetector;
use stacker_core::align::model::{Model, Point, Transform, TransformMode};
use stacker_core::align::pair::{PairAligner, PairMatches};
use stacker_core::align::{StackAligner, WorkResolution};
use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::{GroupEvent, GroupJob, GroupPipeline};
use stacker_core::stack::settings::{AlignParameters, SkipLinks, StackSettings};
use stacker_core_fixtures::{PeakMemory, RealImageSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The number of the first CR3 file of IMG1.
const FIRST: u32 = 9816;
/// The number of the last CR3 file of IMG1.
const LAST: u32 = 9844;
/// The peak resident memory the run may reach, in kB.
const LIMIT_KB: u64 = 5 * 1024 * 1024;

/// The time of the last event of each stage, since the start.
#[derive(Default)]
struct StageTimes {
    prepared: Duration,
    aligned: Duration,
    classified: Duration,
    cropped: Duration,
    /// `(RssAnon, RssFile)` in kB at the last event of each stage.
    resident: [(u64, u64); 4],
}

/// The steps and reports of the real-data speed tests on IMG1.
struct RealStackRun;

impl RealStackRun {
    /// A directory of symlinks to IMG1's frames; outputs land next to the links.
    fn first_bracket_links(name: &str) -> (PathBuf, Vec<PathBuf>) {
        let images = RealImageSet::image_tests_directory();
        let links = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&links);
        std::fs::create_dir_all(&links).unwrap();
        let files = (FIRST..=LAST)
            .map(|number| {
                let file = format!("IMG_{number}.CR3");
                let link = links.join(&file);
                std::os::unix::fs::symlink(images.join(&file).canonicalize().unwrap(), &link)
                    .unwrap();
                link
            })
            .collect();
        (links, files)
    }

    /// The largest distance in pixels between the corners of the frame under two transforms.
    fn corner_error(first: &Transform, second: &Transform, width: f64, height: f64) -> f64 {
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
            .iter()
            .map(|&(corner_x, corner_y)| {
                let (moved, other) = (
                    first.apply(Point::new(corner_x, corner_y)),
                    second.apply(Point::new(corner_x, corner_y)),
                );
                (moved.x - other.x).hypot(moved.y - other.y)
            })
            .fold(0.0, f64::max)
    }

    /// Records the time and the memory of the stage that `event` starts.
    fn record(times: &Mutex<StageTimes>, start: Instant, event: GroupEvent) {
        let now = start.elapsed();
        let mut times = times.lock().unwrap();
        match event {
            GroupEvent::Preparing(_) => {
                times.prepared = now;
                times.resident[0] = PeakMemory::resident_split_kb();
            }
            GroupEvent::Aligning(_) => {
                times.aligned = now;
                times.resident[1] = PeakMemory::resident_split_kb();
            }
            GroupEvent::Classified(_) => {
                times.classified = now;
                times.resident[2] = PeakMemory::resident_split_kb();
            }
            GroupEvent::Cropped(_) => times.cropped = now,
            _ => {}
        }
    }

    /// Prints the stage times, the memory after each stage and the fusion timings.
    fn print_report(times: &StageTimes, total: Duration, peak: u64) {
        let (decode, write) = stacker_core::io::cache::DecodeWorkers::take_build_times();
        println!(
            "IMG1 cache: decode {decode:.1} s, write {write:.1} s (summed over the decode threads)"
        );
        let seconds = |duration: Duration| duration.as_secs_f64();
        println!(
            "IMG1 stages: cache {:.1} s, alignment {:.1} s, classification {:.1} s, crop {:.1} s, fusion and write {:.1} s, total {:.1} s, VmHWM {:.2} GB",
            seconds(times.prepared),
            seconds(times.aligned.saturating_sub(times.prepared)),
            seconds(times.classified.saturating_sub(times.aligned)),
            seconds(times.cropped.saturating_sub(times.classified)),
            seconds(total.saturating_sub(times.cropped)),
            seconds(total),
            peak as f64 / 1024.0 / 1024.0
        );
        let megabytes = |kilobytes: u64| kilobytes as f64 / 1024.0;
        for (name, (anonymous, file)) in ["cache", "alignment", "classification", "end"]
            .iter()
            .zip(times.resident)
        {
            println!(
                "IMG1 RSS after {name}: RssAnon {:.0} MB, RssFile {:.0} MB",
                megabytes(anonymous),
                megabytes(file)
            );
        }
        let fusion = stacker_core::fusion::timing::Stage::take_seconds();
        println!(
            "IMG1 fusion: resample {:.1} s (depth pass) + {:.1} s (blend pass), blend waited {:.1} s for decodes, focus measure and accumulation {:.1} s, regularise {:.1} s, blend compute {:.1} s, write {:.1} s",
            fusion[0],
            fusion[1],
            fusion[6],
            (fusion[2] - fusion[0] - fusion[3]).max(0.0),
            fusion[3],
            (fusion[4] - fusion[1]).max(0.0),
            fusion[5]
        );
    }

    /// The absolute drift against a dump of the original alignment, when the diagnostic file
    /// exists: printed only, chain drift is not registration error.
    fn print_absolute_drift(transforms: &[Transform], size: (f64, f64)) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diag/out/ref.txt");
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let mut worst: f64 = 0.0;
        for (index, line) in text.lines().skip(1).enumerate().take(transforms.len()) {
            let values: Vec<f64> = line
                .split(' ')
                .skip(1)
                .filter_map(|word| word.parse().ok())
                .collect();
            if values.len() < 9 {
                continue;
            }
            let transform = Transform([
                [values[0], values[1], values[2]],
                [values[3], values[4], values[5]],
                [values[6], values[7], values[8]],
            ]);
            worst = worst.max(Self::corner_error(
                &transforms[index],
                &transform,
                size.0,
                size.1,
            ));
        }
        println!("absolute corner drift against ref.txt (not asserted): {worst:.3} px");
    }
}

/// IMG1 (29 frames of 6024x4020) stacks with the default settings in 90 seconds and under 5 GB
/// peak memory (STK-02 AC 7, STK-03 AC 14).
#[test]
fn real_first_bracket_stacks_within_90_seconds() {
    let (links, files) = RealStackRun::first_bracket_links("real_speed_links");
    let frames: Vec<Arc<dyn FrameSource>> = files
        .iter()
        .map(|path| Arc::new(FileSource::new(path.clone())) as Arc<dyn FrameSource>)
        .collect();
    let job = GroupJob {
        group: GroupId(1),
        name: "IMG1".into(),
        dir: links.clone(),
        frames,
    };
    PeakMemory::reset_peak();
    let start = Instant::now();
    let times = Mutex::new(StageTimes::default());
    // Depth map, default settings.
    let output = GroupPipeline::process(
        &job,
        &StackSettings::default(),
        &|event: GroupEvent| RealStackRun::record(&times, start, event),
        &CancelToken::new(),
    )
    .unwrap();
    let total = start.elapsed();
    let mut times = times.into_inner().unwrap();
    times.resident[3] = PeakMemory::resident_split_kb();
    let peak = PeakMemory::peak_kb();
    RealStackRun::print_report(&times, total, peak);
    assert!(
        output.starts_with(&links) && output.exists(),
        "{}",
        output.display()
    );
    assert!(total.as_secs() <= 90, "took {:.0} s", total.as_secs_f64());
    assert!(peak < LIMIT_KB, "VmHWM {peak} kB");
}

/// The fast alignment settings land within a quarter of a pixel of the original high-effort
/// settings on every neighbouring pair of IMG1 (STK-02 AC 16).
#[test]
fn real_first_bracket_fast_alignment_matches_reference() {
    let (_, files) = RealStackRun::first_bracket_links("real_speed_ref_links");
    let sources: Vec<FileSource> = files.into_iter().map(FileSource::new).collect();
    let sources_as_frames: Vec<&dyn FrameSource> = sources
        .iter()
        .map(|source| source as &dyn FrameSource)
        .collect();
    let fast = AlignParameters::default();
    assert_eq!(fast.skip_links, SkipLinks::OnFailure);
    let alignment = StackAligner::align_with(
        &sources_as_frames,
        TransformMode::Auto,
        WorkResolution::Full,
        &fast,
        &|_: Progress| {},
        &CancelToken::new(),
    )
    .unwrap();
    // The original high-effort settings: 20 iterations, 4 rounds, serial.
    let original = AlignParameters {
        coarse_iterations: 50,
        full_res_iterations: 20,
        projection_rounds: 4,
        full_res_rounds: 4,
        parallel_links: 1,
        ..AlignParameters::default()
    };
    let (width, height) = (
        alignment.sizes[0].width as f64,
        alignment.sizes[0].height as f64,
    );
    RealStackRun::print_absolute_drift(&alignment.transforms, (width, height));
    let mut worst: f64 = 0.0;
    let mut plane = FeatureDetector::luminance(&sources[0].decode(false).unwrap());
    for link in 0..sources.len() - 1 {
        let next = FeatureDetector::luminance(&sources[link + 1].decode(false).unwrap());
        let model = alignment.pairs[link]
            .as_ref()
            .map(|pair| pair.model)
            .unwrap_or(Model::Similarity);
        let matches = PairMatches::of(&plane, &next).unwrap();
        let reference =
            PairAligner::align_matched(&plane, &next, &matches, model, None, &original, 0).unwrap();
        let relative =
            alignment.transforms[link + 1].compose(&alignment.transforms[link].inverse());
        let error = RealStackRun::corner_error(&relative, &reference.transform, width, height);
        println!(
            "pair {link}-{}: relative corner error {error:.3} px",
            link + 1
        );
        worst = worst.max(error);
        plane = next;
    }
    println!("worst relative corner error {worst:.3} px");
    assert!(worst <= 0.25, "worst relative corner error {worst} px");
}
