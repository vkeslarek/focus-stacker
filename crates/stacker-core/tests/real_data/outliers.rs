//! Outlier detection on the user's real CR3 groups (OUT-01 AC 6 and 7, AD-005).
//! Fails, never skips, when the files are missing. Fabricated outliers exist
//! only in memory; nothing is written under `image_tests/`.

use stacker_core::image::Rgb16;
use stacker_core::io::source::{FileSource, FrameSource, MappedSource};
use stacker_core::jobs::CancelToken;
use stacker_core::library::GroupId;
use stacker_core::outlier::GroupAnalysis;
use stacker_core::outlier::classify::FrameClass;
use stacker_core::stack::pipeline::{GroupJob, GroupPipeline};
use stacker_core::stack::settings::StackSettings;
use stacker_core::testkit::fabricate::Displacement;
use stacker_core_fixtures::RealImageSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The analysis of real groups and the reports the outlier tests print.
struct RealOutliers;

impl RealOutliers {
    /// Classifies through the path processing takes: frame cache, full-resolution
    /// alignment with the default settings, `OutlierAnalysis::run`.
    fn analyze(frames: Vec<Arc<dyn FrameSource>>) -> GroupAnalysis {
        let job = GroupJob {
            group: GroupId(1),
            name: "group".into(),
            dir: PathBuf::new(),
            frames,
        };
        GroupPipeline::classify(&job, &StackSettings::default(), &CancelToken::new())
            .expect("analysis")
    }

    /// The frames that are `Excluded`, with their names and deciding values.
    fn excluded(analysis: &GroupAnalysis, names: &[String]) -> Vec<String> {
        analysis
            .frames
            .iter()
            .zip(names)
            .filter(|(frame, _)| frame.class == FrameClass::Excluded)
            .map(|(frame, name)| format!("{name}: {:?} {:?}", frame.deciding, frame.decode_error))
            .collect()
    }

    /// The links with the largest coherent cluster, for the margins to be visible.
    fn print_clusters(label: &str, analysis: &GroupAnalysis, names: &[String]) {
        let mut clusters: Vec<(f32, usize, usize)> = analysis
            .links
            .iter()
            .filter_map(|link| {
                link.metrics
                    .iter()
                    .find(|metric| {
                        metric.metric == stacker_core::outlier::Metric::TileCoherentCluster
                    })
                    .map(|metric| (metric.value, link.from, link.to))
            })
            .collect();
        clusters.sort_by(|first, second| second.0.total_cmp(&first.0));
        for (cluster, from, to) in clusters.iter().take(4) {
            eprintln!(
                "{label}: cluster {cluster:.4} link {} -> {}",
                names[*from], names[*to]
            );
        }
    }

    /// Analyses every group of the ground truth and returns what went wrong: whether
    /// `IMG_9769.CR3` was found, and one line per frame with the wrong class.
    fn check_only_the_bad_frame_is_excluded(
        directory: &Path,
        groups: &[(String, Vec<String>)],
    ) -> (bool, Vec<String>) {
        let mut failures: Vec<String> = Vec::new();
        let mut seen_bad_frame = false;
        for (name, files) in groups {
            let sources: Vec<Arc<dyn FrameSource>> = files
                .iter()
                .map(|file| Arc::new(FileSource::new(directory.join(file))) as Arc<dyn FrameSource>)
                .collect();
            let analysis = Self::analyze(sources);
            let suspect = analysis
                .frames
                .iter()
                .filter(|frame| frame.class == FrameClass::Suspect)
                .count();
            let bad = Self::excluded(&analysis, files);
            eprintln!(
                "{name}: {} frames, {suspect} suspect, {} excluded",
                files.len(),
                bad.len()
            );
            Self::print_clusters(name, &analysis, files);
            for (frame, file) in analysis.frames.iter().zip(files) {
                if file == "IMG_9769.CR3" {
                    seen_bad_frame = true;
                    if frame.class != FrameClass::Excluded {
                        failures.push(format!(
                            "{name}: {file} is {:?}, expected Excluded",
                            frame.class
                        ));
                    }
                } else if frame.class == FrameClass::Excluded {
                    failures.push(format!(
                        "{name}: {file} is Excluded ({:?} {:?}), expected Included or Suspect",
                        frame.deciding, frame.decode_error
                    ));
                }
            }
        }
        (seen_bad_frame, failures)
    }

    /// The frames of the host group with a frame of another group and a displaced frame
    /// added, and the names that say which is which.
    fn with_injected_outliers(
        directory: &Path,
        groups: &[(String, Vec<String>)],
        host: usize,
    ) -> (Vec<Arc<dyn FrameSource>>, Vec<String>) {
        let other = (host + 1) % groups.len();
        let files = &groups[host].1;
        let displaced_at = files.len() * 3 / 4;
        let foreign_at = files.len() / 2;

        // The cache decodes at full size and the map runs after decoding, so the
        // 40 px here are those OUT-01 AC 7 asks for.
        let displace = |image: Rgb16| Displacement::region(&image, 0.10, 40, 0);
        let foreign_file = &groups[other].1[0];
        let mut frames: Vec<Arc<dyn FrameSource>> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for (position, file) in files.iter().enumerate() {
            if position == foreign_at {
                frames.push(Arc::new(FileSource::new(directory.join(foreign_file))));
                names.push(format!("{foreign_file} (from {})", groups[other].0));
            }
            if position == displaced_at {
                frames.push(Arc::new(MappedSource {
                    inner: FileSource::new(directory.join(file)),
                    map: displace,
                }));
                names.push(format!("{file} (region displaced)"));
            } else {
                frames.push(Arc::new(FileSource::new(directory.join(file))));
                names.push(file.clone());
            }
        }
        (frames, names)
    }
}

/// Of the real groups only `IMG_9769.CR3` is excluded; every other frame is included or
/// suspect (OUT-01 AC 6).
#[test]
fn real_groups_exclude_only_the_known_bad_frame() {
    let directory = RealImageSet::image_tests_directory();
    let groups = RealImageSet::ground_truth_in_capture_order();
    assert_eq!(groups.len(), 5, "groups in groups.json");
    // Every group is analysed and reported before the assertion at the end.
    let (seen_bad_frame, failures) =
        RealOutliers::check_only_the_bad_frame_is_excluded(&directory, &groups);
    assert!(
        seen_bad_frame,
        "IMG_9769.CR3 is not in any group of groups.json"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A frame of another group and a displaced region, put into the smallest real group, are both
/// excluded (OUT-01 AC 7).
#[test]
fn real_group_injected_outliers_are_excluded() {
    let directory = RealImageSet::image_tests_directory();
    let groups = RealImageSet::ground_truth_in_capture_order();
    // The smallest group hosts both fabricated outliers; the first frame of
    // the group before it is the frame from another group.
    let host = (0..groups.len())
        .min_by_key(|&group| groups[group].1.len())
        .expect("groups");
    let (frames, names) = RealOutliers::with_injected_outliers(&directory, &groups, host);
    let analysis = RealOutliers::analyze(frames);
    RealOutliers::print_clusters("injected", &analysis, &names);

    let class_of = |label: &str| {
        let at = names
            .iter()
            .position(|name| name.contains(label))
            .expect(label);
        analysis.frames[at].class
    };
    let report = format!(
        "group {}: excluded {:?}",
        groups[host].0,
        RealOutliers::excluded(&analysis, &names)
    );
    assert_eq!(class_of("from"), FrameClass::Excluded, "{report}");
    assert_eq!(
        class_of("region displaced"),
        FrameClass::Excluded,
        "{report}"
    );
}
