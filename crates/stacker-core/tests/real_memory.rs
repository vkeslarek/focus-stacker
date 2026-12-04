#![cfg(feature = "real-data")]
//! Stacks every real group of `groups.json` with each fusion method through
//! the session and checks the outputs and the peak resident memory
//! (STK-03 AC 14, A19, AD-005). The CR3 files are reached through a directory
//! of symlinks under the target directory, so every output lands outside
//! `image_tests/`. Fails, never skips, when the files are missing.

use stacker_core::library::{EditOp, ItemState};
use stacker_core::session::{NavOutcome, Session};
use stacker_core::stack::batch::GroupRunState;
use stacker_core::stack::settings::MethodChoice;
use stacker_core::testkit::tiffcheck::read_tags;
use stacker_core::wizard::AnalysisState;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const FULL: (u32, u32) = (6024, 4020);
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

/// `(name, files)` per group of `groups.json`; the file has a fixed shape, so
/// it is read by scanning for `"name"` keys and quoted `.CR3` strings.
fn ground_truth(dir: &Path) -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(dir.join("groups.json")).expect("groups.json");
    let strings = |chunk: &str| -> Vec<String> {
        chunk
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    text.split("\"name\"")
        .skip(1)
        .map(|chunk| {
            let all = strings(chunk);
            let files = all
                .iter()
                .filter(|s| s.ends_with(".CR3"))
                .cloned()
                .collect();
            (all[0].clone(), files)
        })
        .collect()
}

/// Every path under `dir` with its size and modification time.
fn listing(dir: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            let meta = e.metadata().unwrap();
            if meta.is_dir() {
                todo.push(e.path());
            }
            out.push((e.path(), meta.len(), meta.modified().unwrap()));
        }
    }
    out.sort();
    out
}

/// Peak resident set of this process in kB (`VmHWM`).
fn peak_rss_kb() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmHWM:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .expect("VmHWM in /proc/self/status")
}

fn pump_until(s: &mut Session, what: &str, mut done: impl FnMut(&Session) -> bool) {
    let start = Instant::now();
    while !done(s) {
        assert!(
            start.elapsed() < Duration::from_secs(3 * 3600),
            "timeout: {what}"
        );
        s.pump();
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn real_groups_stack_under_5gb_peak_rss() {
    let images = image_tests_dir();
    let before = listing(&images);
    let groups = ground_truth(&images);
    assert_eq!(groups.len(), 5, "groups in groups.json");

    // A directory of symlinks: the outputs go next to the links.
    let links = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("real_memory_links");
    let _ = std::fs::remove_dir_all(&links);
    std::fs::create_dir_all(&links).unwrap();
    for (_, files) in &groups {
        for f in files {
            std::os::unix::fs::symlink(images.join(f).canonicalize().unwrap(), links.join(f))
                .unwrap();
        }
    }

    let mut s = Session::new(Arc::new(|| {}));
    assert_eq!(s.open_dir(&links), NavOutcome::Opened);
    pump_until(&mut s, "thumbnails", |s| {
        s.library()
            .items()
            .iter()
            .all(|i| !matches!(i.state, ItemState::Pending))
    });
    for (_, files) in &groups {
        let items = s
            .library()
            .items()
            .iter()
            .filter(|i| files.contains(&i.file_name))
            .map(|i| i.id)
            .collect();
        s.edit(EditOp::CreateGroup { items }).unwrap();
    }
    assert_eq!(s.library().groups().len(), 5);
    let group_ids: Vec<_> = s.library().groups().iter().map(|g| g.id).collect();
    for g in &group_ids {
        s.select_group(*g, true);
    }

    // Per method: (group index, seconds, output) of the finished groups.
    let mut sizes: Vec<Vec<(u32, u32)>> = Vec::new();
    for method in [MethodChoice::DepthMap, MethodChoice::Pyramid] {
        s.open_wizard().unwrap();
        pump_until(&mut s, "analysis", |s| {
            s.wizard()
                .unwrap()
                .groups()
                .iter()
                .all(|g| g.analysis == AnalysisState::Done)
        });
        let w = s.wizard_mut().unwrap();
        w.next().unwrap();
        let mut settings = *w.settings();
        settings.method = method;
        w.set_settings(settings);
        s.start_processing().unwrap();

        // Wall time per group, as seen by the pump loop.
        let started = Instant::now();
        let mut began: Vec<Option<Instant>> = vec![None; 5];
        let mut ended: Vec<Option<Instant>> = vec![None; 5];
        pump_until(&mut s, "batch", |s| {
            let batch = s.wizard().unwrap().batch().unwrap();
            let now = Instant::now();
            for (i, g) in batch.groups.iter().enumerate() {
                if g.state != GroupRunState::Queued && began[i].is_none() {
                    began[i] = Some(now);
                }
                if g.state.is_final() && ended[i].is_none() {
                    ended[i] = Some(now);
                }
            }
            batch.finished()
        });
        let batch = s.wizard().unwrap().batch().unwrap().clone();
        let mut this_method = Vec::new();
        for (i, run) in batch.groups.iter().enumerate() {
            let GroupRunState::Done { output } = &run.state else {
                panic!("{method:?} group {i} ended {:?}", run.state);
            };
            let secs = ended[i]
                .unwrap()
                .duration_since(began[i].unwrap())
                .as_secs();
            assert!(
                output.starts_with(links.join("stacked")),
                "output outside the symlink directory: {}",
                output.display()
            );
            let tags = read_tags(output).unwrap();
            assert_eq!(
                tags.bits_per_sample,
                vec![16, 16, 16],
                "{}",
                output.display()
            );
            assert_eq!(tags.samples_per_pixel, 3);
            eprintln!(
                "REAL {method:?} group {} ({} frames): {secs} s, {}x{}, {}",
                i + 1,
                groups[i].1.len(),
                tags.width,
                tags.height,
                output.display()
            );
            this_method.push((tags.width, tags.height));
        }
        eprintln!(
            "REAL {method:?}: batch {} s, peak RSS so far {} MB",
            started.elapsed().as_secs(),
            peak_rss_kb() / 1024
        );
        sizes.push(this_method);
        s.close_wizard().unwrap();
    }

    // The crop does not depend on the fusion method; it covers most of the frame.
    assert_eq!(sizes[0], sizes[1], "both methods share each group's crop");
    for &(w, h) in &sizes[0] {
        assert!(w <= FULL.0 && h <= FULL.1, "{w}x{h} exceeds the frame");
        assert!(
            w * 10 >= FULL.0 * 9 && h * 10 >= FULL.1 * 9,
            "{w}x{h}: the crop lost more than 10% of the frame"
        );
    }
    assert_eq!(
        std::fs::read_dir(links.join("stacked")).unwrap().count(),
        10,
        "5 groups x 2 methods"
    );

    let peak = peak_rss_kb();
    eprintln!("REAL peak RSS (VmHWM): {} MB", peak / 1024);
    assert!(peak < LIMIT_KB, "peak RSS {} MB reaches 5 GB", peak / 1024);
    assert_eq!(listing(&images), before, "image_tests/ was changed");
}
