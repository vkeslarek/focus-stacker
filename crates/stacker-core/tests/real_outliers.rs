#![cfg(feature = "real-data")]
//! Outlier detection on the user's real CR3 groups (OUT-01 AC 6 and 7, AD-005).
//! Fails, never skips, when the files are missing. Fabricated outliers exist
//! only in memory; nothing is written under `image_tests/`.

use stacker_core::image::Rgb16;
use stacker_core::io::source::{FileSource, FrameSource, MappedSource};
use stacker_core::jobs::CancelToken;
use stacker_core::library::GroupId;
use stacker_core::outlier::GroupAnalysis;
use stacker_core::outlier::classify::FrameClass;
use stacker_core::stack::pipeline::{GroupJob, classify_group};
use stacker_core::stack::settings::StackSettings;
use stacker_core::testkit::fabricate::displace_region;
use std::path::PathBuf;
use std::sync::Arc;

/// The grouping ground truth, labelled by the user (spec A14).
const GROUND_TRUTH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/groups.json");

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

/// `(name, files in capture order)` per group of `groups.json`. The file has
/// a fixed shape, so it is read by scanning for `"name"` keys and quoted
/// `.CR3` strings.
fn ground_truth() -> Vec<(String, Vec<String>)> {
    let text = std::fs::read_to_string(GROUND_TRUTH).expect("tests/data/groups.json");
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
            let mut files: Vec<String> = all
                .iter()
                .filter(|s| s.ends_with(".CR3"))
                .cloned()
                .collect();
            files.sort();
            (all[0].clone(), files)
        })
        .collect()
}

/// Classifies through the path processing takes: frame cache, full-resolution
/// alignment with the default settings, `classify_aligned`.
fn analyze(frames: Vec<Arc<dyn FrameSource>>) -> GroupAnalysis {
    let job = GroupJob {
        group: GroupId(1),
        name: "group".into(),
        dir: PathBuf::new(),
        frames,
    };
    classify_group(&job, &StackSettings::default(), &CancelToken::new()).expect("analysis")
}

/// The frames that are `Excluded`, with their names and deciding values.
fn excluded(a: &GroupAnalysis, names: &[String]) -> Vec<String> {
    a.frames
        .iter()
        .zip(names)
        .filter(|(f, _)| f.class == FrameClass::Excluded)
        .map(|(f, name)| format!("{name}: {:?} {:?}", f.deciding, f.decode_error))
        .collect()
}

/// The links with the largest coherent cluster, for the margins to be visible.
fn print_clusters(label: &str, a: &GroupAnalysis, names: &[String]) {
    let mut v: Vec<(f32, usize, usize)> = a
        .links
        .iter()
        .filter_map(|l| {
            l.metrics
                .iter()
                .find(|m| m.metric == stacker_core::outlier::Metric::TileCoherentCluster)
                .map(|m| (m.value, l.from, l.to))
        })
        .collect();
    v.sort_by(|x, y| y.0.total_cmp(&x.0));
    for (c, f, t) in v.iter().take(4) {
        eprintln!(
            "{label}: cluster {c:.4} link {} -> {}",
            names[*f], names[*t]
        );
    }
}

#[test]
fn real_groups_exclude_only_img_9769() {
    let dir = image_tests_dir();
    let groups = ground_truth();
    assert_eq!(groups.len(), 5, "groups in groups.json");
    // Every group is analysed and reported before the assertion at the end.
    let mut failures: Vec<String> = Vec::new();
    let mut seen_9769 = false;
    for (name, files) in &groups {
        let sources: Vec<Arc<dyn FrameSource>> = files
            .iter()
            .map(|f| Arc::new(FileSource::new(dir.join(f))) as Arc<dyn FrameSource>)
            .collect();
        let a = analyze(sources);
        let suspect = a
            .frames
            .iter()
            .filter(|f| f.class == FrameClass::Suspect)
            .count();
        let bad = excluded(&a, files);
        eprintln!(
            "{name}: {} frames, {suspect} suspect, {} excluded",
            files.len(),
            bad.len()
        );
        print_clusters(name, &a, files);
        for (f, file) in a.frames.iter().zip(files) {
            if file == "IMG_9769.CR3" {
                seen_9769 = true;
                if f.class != FrameClass::Excluded {
                    failures.push(format!(
                        "{name}: {file} is {:?}, expected Excluded",
                        f.class
                    ));
                }
            } else if f.class == FrameClass::Excluded {
                failures.push(format!(
                    "{name}: {file} is Excluded ({:?} {:?}), expected Included or Suspect",
                    f.deciding, f.decode_error
                ));
            }
        }
    }
    assert!(seen_9769, "IMG_9769.CR3 is not in any group of groups.json");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn real_group_injected_outliers_are_excluded() {
    let dir = image_tests_dir();
    let groups = ground_truth();
    // The smallest group hosts both fabricated outliers; the first frame of
    // the group before it is the frame from another group.
    let host = (0..groups.len())
        .min_by_key(|&g| groups[g].1.len())
        .expect("groups");
    let other = (host + 1) % groups.len();
    let (name, files) = &groups[host];
    let displaced_at = files.len() * 3 / 4;
    let foreign_at = files.len() / 2;

    // The cache decodes at full size and the map runs after decoding, so the
    // 40 px here are those OUT-01 AC 7 asks for.
    let displace = |img: Rgb16| displace_region(&img, 0.10, 40, 0);
    let foreign_file = &groups[other].1[0];
    let mut frames: Vec<Arc<dyn FrameSource>> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (k, f) in files.iter().enumerate() {
        if k == foreign_at {
            frames.push(Arc::new(FileSource::new(dir.join(foreign_file))));
            names.push(format!("{foreign_file} (from {})", groups[other].0));
        }
        if k == displaced_at {
            frames.push(Arc::new(MappedSource {
                inner: FileSource::new(dir.join(f)),
                map: displace,
            }));
            names.push(format!("{f} (region displaced)"));
        } else {
            frames.push(Arc::new(FileSource::new(dir.join(f))));
            names.push(f.clone());
        }
    }
    let a = analyze(frames);
    print_clusters("injected", &a, &names);

    let class_of = |label: &str| {
        let at = names.iter().position(|n| n.contains(label)).expect(label);
        a.frames[at].class
    };
    let report = format!("group {name}: excluded {:?}", excluded(&a, &names));
    assert_eq!(class_of("from"), FrameClass::Excluded, "{report}");
    assert_eq!(
        class_of("region displaced"),
        FrameClass::Excluded,
        "{report}"
    );
}
