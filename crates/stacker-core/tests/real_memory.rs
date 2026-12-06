//! Stacks every real group of `groups.json` with each fusion method through
//! the session and checks the outputs and the peak resident memory
//! (STK-03 AC 14, A19, AD-005). The CR3 files are reached through a directory
//! of symlinks under the target directory, so every output lands outside
//! `image_tests/`. Fails, never skips, when the files are missing.

#![cfg(target_os = "linux")]

use stacker_core::library::{EditOperation, ItemState};
use stacker_core::session::{NavigationOutcome, Session};
use stacker_core::stack::batch::GroupRunState;
use stacker_core::stack::settings::MethodChoice;
use stacker_core::testkit::tiff_check::TiffTags;
use stacker_core_fixtures::{PeakMemory, RealImageSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The size of an uncropped frame in pixels.
const FULL: (u32, u32) = (6024, 4020);
/// The peak resident memory the run may reach, in kB.
const LIMIT_KB: u64 = 5 * 1024 * 1024;

/// The readings and steps of the real-data memory test.
struct RealMemory;

impl RealMemory {
    /// Every path under `directory` with its size and modification time.
    fn listing(directory: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
        let mut found = Vec::new();
        let mut pending = vec![directory.to_path_buf()];
        while let Some(current) = pending.pop() {
            for entry in std::fs::read_dir(&current).unwrap() {
                let entry = entry.unwrap();
                let metadata = entry.metadata().unwrap();
                if metadata.is_dir() {
                    pending.push(entry.path());
                }
                found.push((entry.path(), metadata.len(), metadata.modified().unwrap()));
            }
        }
        found.sort();
        found
    }

    /// Pumps the session until `done` holds, failing after three hours.
    fn pump_until(session: &mut Session, what: &str, mut done: impl FnMut(&Session) -> bool) {
        let start = Instant::now();
        while !done(session) {
            assert!(
                start.elapsed() < Duration::from_secs(3 * 3600),
                "timeout: {what}"
            );
            session.pump();
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A directory of symlinks to the frames of `groups`: the outputs go next to the links.
    fn link_groups(images: &Path, groups: &[(String, Vec<String>)]) -> PathBuf {
        let links = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("real_memory_links");
        let _ = std::fs::remove_dir_all(&links);
        std::fs::create_dir_all(&links).unwrap();
        for (_, files) in groups {
            for file in files {
                std::os::unix::fs::symlink(
                    images.join(file).canonicalize().unwrap(),
                    links.join(file),
                )
                .unwrap();
            }
        }
        links
    }

    /// A session opened on `links` with one selected group per group of the ground truth.
    fn grouped_session(links: &Path, groups: &[(String, Vec<String>)]) -> Session {
        let mut session = Session::new(Arc::new(|| {}));
        assert_eq!(session.open_directory(links), NavigationOutcome::Opened);
        Self::pump_until(&mut session, "thumbnails", |session| {
            session
                .library()
                .items()
                .iter()
                .all(|item| !matches!(item.state, ItemState::Pending))
        });
        for (_, files) in groups {
            let items = session
                .library()
                .items()
                .iter()
                .filter(|item| files.contains(&item.file_name))
                .map(|item| item.id)
                .collect();
            session.edit(EditOperation::CreateGroup { items }).unwrap();
        }
        assert_eq!(session.library().groups().len(), 5);
        let group_ids: Vec<_> = session
            .library()
            .groups()
            .iter()
            .map(|group| group.id)
            .collect();
        for group in &group_ids {
            session.select_group(*group, true);
        }
        session
    }

    /// Stacks every group with `method` and returns when each group began and ended, measured by
    /// the pump loop. A group that never began or ended has `None`.
    fn run_batch(
        session: &mut Session,
        method: MethodChoice,
    ) -> Vec<(Option<Instant>, Option<Instant>)> {
        session.open_wizard().unwrap();
        let wizard = session.wizard_mutable().unwrap();
        wizard.advance().unwrap();
        let mut settings = *wizard.settings();
        settings.method = method;
        wizard.set_settings(settings);
        session.start_processing().unwrap();

        let mut began: Vec<Option<Instant>> = vec![None; 5];
        let mut ended: Vec<Option<Instant>> = vec![None; 5];
        Self::pump_until(session, "batch", |session| {
            let batch = session.wizard().unwrap().batch().unwrap();
            let now = Instant::now();
            for (index, group) in batch.groups.iter().enumerate() {
                if group.state != GroupRunState::Queued && began[index].is_none() {
                    began[index] = Some(now);
                }
                if group.state.is_final() && ended[index].is_none() {
                    ended[index] = Some(now);
                }
            }
            batch.finished()
        });
        began.into_iter().zip(ended).collect()
    }

    /// Checks the output of every group of the finished batch and returns the sizes of the
    /// pictures.
    fn check_outputs(
        session: &Session,
        method: MethodChoice,
        links: &Path,
        groups: &[(String, Vec<String>)],
        spans: &[(Option<Instant>, Option<Instant>)],
    ) -> Vec<(u32, u32)> {
        let batch = session.wizard().unwrap().batch().unwrap().clone();
        let mut sizes = Vec::new();
        for (index, run) in batch.groups.iter().enumerate() {
            let GroupRunState::Done { output } = &run.state else {
                panic!("{method:?} group {index} ended {:?}", run.state);
            };
            assert!(
                output.starts_with(links.join("stacked")),
                "output outside the symlink directory: {}",
                output.display()
            );
            let (began, ended) = spans[index];
            let seconds = ended
                .zip(began)
                .map(|(ended, began)| ended.duration_since(began).as_secs())
                .unwrap_or_else(|| panic!("{method:?} group {index} has no start or end time"));
            let tags = TiffTags::read(output).unwrap();
            assert_eq!(
                tags.bits_per_sample,
                vec![16, 16, 16],
                "{}",
                output.display()
            );
            assert_eq!(tags.samples_per_pixel, 3);
            eprintln!(
                "REAL {method:?} group {} ({} frames): {} s, {}x{}, {}",
                index + 1,
                groups[index].1.len(),
                seconds,
                tags.width,
                tags.height,
                output.display()
            );
            sizes.push((tags.width, tags.height));
        }
        sizes
    }
}

/// Stacking all five real groups with both fusion methods writes 16-bit pictures with the crop
/// of each group, leaves `image_tests/` unchanged and keeps the peak memory under 5 GB.
#[test]
fn real_groups_stack_within_the_memory_limit() {
    let images = RealImageSet::image_tests_directory();
    let before = RealMemory::listing(&images);
    let groups = RealImageSet::ground_truth();
    assert_eq!(groups.len(), 5, "groups in groups.json");

    let links = RealMemory::link_groups(&images, &groups);
    let mut session = RealMemory::grouped_session(&links, &groups);

    // Per method: the sizes of the finished groups.
    let mut sizes: Vec<Vec<(u32, u32)>> = Vec::new();
    for method in [MethodChoice::DepthMap, MethodChoice::Pyramid] {
        let started = Instant::now();
        let spans = RealMemory::run_batch(&mut session, method);
        sizes.push(RealMemory::check_outputs(
            &session, method, &links, &groups, &spans,
        ));
        eprintln!(
            "REAL {method:?}: batch {} s, peak RSS so far {} MB",
            started.elapsed().as_secs(),
            PeakMemory::peak_kb() / 1024
        );
        session.close_wizard().unwrap();
    }

    // The crop does not depend on the fusion method; it covers most of the frame.
    assert_eq!(sizes[0], sizes[1], "both methods share each group's crop");
    for &(width, height) in &sizes[0] {
        assert!(
            width <= FULL.0 && height <= FULL.1,
            "{width}x{height} exceeds the frame"
        );
        assert!(
            width * 10 >= FULL.0 * 9 && height * 10 >= FULL.1 * 9,
            "{width}x{height}: the crop lost more than 10% of the frame"
        );
    }
    assert_eq!(
        std::fs::read_dir(links.join("stacked")).unwrap().count(),
        10,
        "5 groups x 2 methods"
    );

    let peak = PeakMemory::peak_kb();
    eprintln!("REAL peak RSS (VmHWM): {} MB", peak / 1024);
    assert!(peak < LIMIT_KB, "peak RSS {} MB reaches 5 GB", peak / 1024);
    assert_eq!(
        RealMemory::listing(&images),
        before,
        "image_tests/ was changed"
    );
}
