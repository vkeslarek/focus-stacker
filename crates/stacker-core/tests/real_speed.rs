#![cfg(feature = "real-data")]
#![cfg(target_os = "linux")]
//! Speed and accuracy of the full-resolution alignment on IMG1 (29 frames,
//! 6024x4020; STK-02 AC 7 and 16, STK-03 AC 14). The CR3 files are reached
//! through a directory of symlinks under the target directory, so every output
//! lands outside `image_tests/`. Fails, never skips, when the files are missing.

use stacker_core::align::features::luminance;
use stacker_core::align::model::{Model, Point, Transform, TransformMode};
use stacker_core::align::pair::{align_matched, pair_matches};
use stacker_core::align::{WorkRes, align_stack_with};
use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::{GroupEvent, GroupJob, process_group};
use stacker_core::stack::settings::{AlignParams, SkipLinks, StackSettings};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FIRST: u32 = 9816;
const LAST: u32 = 9844;
const LIMIT_KB: u64 = 5 * 1024 * 1024;

fn image_tests_dir() -> PathBuf {
    let dir = std::env::var_os("FOCUS_STACKER_IMAGE_TESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../image_tests"));
    assert!(
        dir.is_dir(),
        "real-data tests need the CR3 files: {} is missing; set FOCUS_STACKER_IMAGE_TESTS or put the files in <workspace>/image_tests",
        dir.display()
    );
    dir
}

/// A directory of symlinks to IMG1's frames; outputs land next to the links.
fn img1_links(name: &str) -> (PathBuf, Vec<PathBuf>) {
    let images = image_tests_dir();
    let links = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&links);
    std::fs::create_dir_all(&links).unwrap();
    let files = (FIRST..=LAST)
        .map(|n| {
            let f = format!("IMG_{n}.CR3");
            let link = links.join(&f);
            std::os::unix::fs::symlink(images.join(&f).canonicalize().unwrap(), &link).unwrap();
            link
        })
        .collect();
    (links, files)
}

fn peak_rss_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .expect("VmHWM in /proc/self/status")
}

/// Restarts the peak counter, so an earlier test of this binary does not count.
fn reset_peak_rss() {
    std::fs::write("/proc/self/clear_refs", "5").expect("reset VmHWM");
}

fn corner_error(x: &Transform, y: &Transform, w: f64, h: f64) -> f64 {
    [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
        .iter()
        .map(|&(cx, cy)| {
            let (p, q) = (x.apply(Point::new(cx, cy)), y.apply(Point::new(cx, cy)));
            (p.x - q.x).hypot(p.y - q.y)
        })
        .fold(0.0, f64::max)
}

/// The time of the last event of each stage, since the start.
#[derive(Default)]
struct StageTimes {
    prepared: Duration,
    aligned: Duration,
    classified: Duration,
    cropped: Duration,
    /// `(RssAnon, RssFile)` in kB at the last event of each stage.
    rss: [(u64, u64); 4],
}

/// `(RssAnon, RssFile)` of this process in kB.
fn rss_split_kb() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let field = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .unwrap_or(0)
    };
    (field("RssAnon:"), field("RssFile:"))
}

#[test]
fn real_img1_stacks_within_90_seconds() {
    let (links, files) = img1_links("real_speed_links");
    let frames: Vec<Arc<dyn FrameSource>> = files
        .iter()
        .map(|p| Arc::new(FileSource::new(p.clone())) as Arc<dyn FrameSource>)
        .collect();
    let job = GroupJob {
        group: GroupId(1),
        name: "IMG1".into(),
        dir: links.clone(),
        frames,
    };
    reset_peak_rss();
    let start = Instant::now();
    let times = Mutex::new(StageTimes::default());
    // Depth map, default settings.
    let out = process_group(
        &job,
        &StackSettings::default(),
        &|e: GroupEvent| {
            let now = start.elapsed();
            let mut t = times.lock().unwrap();
            match e {
                GroupEvent::Preparing(_) => {
                    t.prepared = now;
                    t.rss[0] = rss_split_kb();
                }
                GroupEvent::Aligning(_) => {
                    t.aligned = now;
                    t.rss[1] = rss_split_kb();
                }
                GroupEvent::Classified(_) => {
                    t.classified = now;
                    t.rss[2] = rss_split_kb();
                }
                GroupEvent::Cropped(_) => t.cropped = now,
                _ => {}
            }
        },
        &CancelToken::new(),
    )
    .unwrap();
    let total = start.elapsed();
    let mut t = times.into_inner().unwrap();
    t.rss[3] = rss_split_kb();
    let f = stacker_core::fusion::timing::take();
    let (decode, write) = stacker_core::io::cache::take_build_times();
    println!(
        "IMG1 cache: decode {decode:.1} s, write {write:.1} s (summed over the decode threads)"
    );
    let peak = peak_rss_kb();
    let secs = |d: Duration| d.as_secs_f64();
    println!(
        "IMG1 stages: cache {:.1} s, alignment {:.1} s, classification {:.1} s, crop {:.1} s, fusion and write {:.1} s, total {:.1} s, VmHWM {:.2} GB",
        secs(t.prepared),
        secs(t.aligned.saturating_sub(t.prepared)),
        secs(t.classified.saturating_sub(t.aligned)),
        secs(t.cropped.saturating_sub(t.classified)),
        secs(total.saturating_sub(t.cropped)),
        secs(total),
        peak as f64 / 1024.0 / 1024.0
    );
    let mb = |kb: u64| kb as f64 / 1024.0;
    for (name, (anon, file)) in ["cache", "alignment", "classification", "end"]
        .iter()
        .zip(t.rss)
    {
        println!(
            "IMG1 RSS after {name}: RssAnon {:.0} MB, RssFile {:.0} MB",
            mb(anon),
            mb(file)
        );
    }
    println!(
        "IMG1 fusion: resample {:.1} s (depth pass) + {:.1} s (blend pass), blend waited {:.1} s for decodes, focus measure and accumulation {:.1} s, regularise {:.1} s, blend compute {:.1} s, write {:.1} s",
        f[0],
        f[1],
        f[6],
        (f[2] - f[0] - f[3]).max(0.0),
        f[3],
        (f[4] - f[1]).max(0.0),
        f[5]
    );
    assert!(out.starts_with(&links) && out.exists(), "{}", out.display());
    assert!(total.as_secs() <= 90, "took {:.0} s", total.as_secs_f64());
    assert!(peak < LIMIT_KB, "VmHWM {peak} kB");
}

/// The absolute drift against a dump of the original alignment, when the
/// diagnostic file exists: printed only, chain drift is not registration error.
fn print_absolute_drift(transforms: &[Transform], size: (f64, f64)) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/diag/out/ref.txt");
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let mut worst: f64 = 0.0;
    for (k, line) in text.lines().skip(1).enumerate().take(transforms.len()) {
        let v: Vec<f64> = line
            .split(' ')
            .skip(1)
            .filter_map(|x| x.parse().ok())
            .collect();
        if v.len() < 9 {
            continue;
        }
        let t = Transform([[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]]);
        worst = worst.max(corner_error(&transforms[k], &t, size.0, size.1));
    }
    println!("absolute corner drift against ref.txt (not asserted): {worst:.3} px");
}

#[test]
fn real_img1_fast_alignment_matches_reference() {
    let (_, files) = img1_links("real_speed_ref_links");
    let sources: Vec<FileSource> = files.into_iter().map(FileSource::new).collect();
    let refs: Vec<&dyn FrameSource> = sources.iter().map(|s| s as &dyn FrameSource).collect();
    let fast = AlignParams::default();
    assert_eq!(fast.skip_links, SkipLinks::OnFailure);
    let al = align_stack_with(
        &refs,
        TransformMode::Auto,
        WorkRes::Full,
        &fast,
        &|_: Progress| {},
        &CancelToken::new(),
    )
    .unwrap();
    // The original high-effort settings: 20 iterations, 4 rounds, serial.
    let original = AlignParams {
        coarse_iterations: 50,
        full_res_iterations: 20,
        projection_rounds: 4,
        full_res_rounds: 4,
        parallel_links: 1,
        ..AlignParams::default()
    };
    let (w, h) = (al.sizes[0].width as f64, al.sizes[0].height as f64);
    print_absolute_drift(&al.transforms, (w, h));
    let mut worst: f64 = 0.0;
    let mut plane = luminance(&sources[0].decode(false).unwrap());
    for k in 0..sources.len() - 1 {
        let next = luminance(&sources[k + 1].decode(false).unwrap());
        let model = al.pairs[k]
            .as_ref()
            .map(|p| p.model)
            .unwrap_or(Model::Similarity);
        let m = pair_matches(&plane, &next).unwrap();
        let reference = align_matched(&plane, &next, &m, model, None, &original, 0).unwrap();
        let relative = al.transforms[k + 1].compose(&al.transforms[k].inverse());
        let err = corner_error(&relative, &reference.transform, w, h);
        println!("pair {k}-{}: relative corner error {err:.3} px", k + 1);
        worst = worst.max(err);
        plane = next;
    }
    println!("worst relative corner error {worst:.3} px");
    assert!(worst <= 0.25, "worst relative corner error {worst} px");
}
