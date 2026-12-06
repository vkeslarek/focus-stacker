//! Automatic grouping on synthetic scenes written to image files (GRP-01).

use stacker_core::align::model::Transform;
use stacker_core::grouping::verify::SiftVerifier;
use stacker_core::grouping::{AutomaticGrouping, GroupingItem};
use stacker_core::image::Size;
use stacker_core::io::metadata::FrameMetadata;
use stacker_core::io::thumbnail::ThumbnailLoader;
use stacker_core::jobs::{CancelToken, Progress};
use stacker_core::library::ItemId;
use stacker_core::testkit::files::TestFiles;
use stacker_core::testkit::scene::Scene;
use stacker_core_fixtures::{GroupingRun, SyntheticBracket, TemporaryFolder};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Writes scenes to image files and builds the grouping input from them.
struct SceneFiles;

impl SceneFiles {
    /// The size of the frames the verifier tests write.
    const SIZE: Size = Size {
        width: 512,
        height: 384,
    };

    /// Writes `scene` seen through `transform` as `name` in `directory` with the given capture
    /// time.
    fn write_frame(
        directory: &Path,
        name: &str,
        scene: u64,
        transform: &Transform,
        time: i64,
    ) -> PathBuf {
        let path = directory.join(name);
        TestFiles::write_image(
            &path,
            &Scene::render(&Scene::new(scene), Self::SIZE, transform),
        )
        .unwrap();
        TestFiles::set_modified_time(&path, time).unwrap();
        path
    }

    /// The grouping input of the file at `path`, with the given id.
    fn item(id: u32, path: &Path) -> GroupingItem {
        GroupingItem {
            id: ItemId(id),
            path: path.to_path_buf(),
            metadata: FrameMetadata::read(path).unwrap(),
            thumbnail: Arc::new(ThumbnailLoader::load(path, 256).unwrap()),
        }
    }

    /// The grouping input of every path, numbered from 0 in order.
    fn items_of(paths: &[PathBuf]) -> Vec<GroupingItem> {
        paths
            .iter()
            .enumerate()
            .map(|(index, path)| Self::item(index as u32, path))
            .collect()
    }

    /// Scale by `scale` about the centre of a `SIZE` image, then shift by (`shift_x`, `shift_y`).
    fn about_centre(scale: f64, shift_x: f64, shift_y: f64) -> Transform {
        let centre = Transform::translation(
            Self::SIZE.width as f64 / 2.0,
            Self::SIZE.height as f64 / 2.0,
        );
        Transform::translation(shift_x, shift_y)
            .compose(&centre)
            .compose(&Transform::similarity(scale, 0.0, 0.0, 0.0))
            .compose(&centre.inverse())
    }

    /// Scale by `scale` about the centre of an image of `size`.
    fn about_centre_in(size: Size, scale: f64) -> Transform {
        let centre = Transform::translation(size.width as f64 / 2.0, size.height as f64 / 2.0);
        centre
            .compose(&Transform::similarity(scale, 0.0, 0.0, 0.0))
            .compose(&centre.inverse())
    }

    /// The verdict of the SIFT verifier on whether the files `first` and `second` show one scene.
    fn verdict(first: &Path, second: &Path) -> stacker_core::grouping::verify::PairVerdict {
        SiftVerifier::new()
            .same_scene(&Self::item(0, first), &Self::item(1, second))
            .unwrap()
    }
}

/// The SIFT verifier accepts two frames of one scene when one is magnified by 5 percent, and reports a scale within 0.02 of 1.05.
#[test]
fn verifier_accepts_same_scene_with_5_percent_scale() {
    let directory = TemporaryFolder::create("verify_scale");
    let first = SceneFiles::write_frame(&directory, "a.png", 3, &Transform::identity(), 1000);
    let second = SceneFiles::write_frame(
        &directory,
        "b.png",
        3,
        &SceneFiles::about_centre(1.05, 0.0, 0.0),
        1001,
    );
    let verdict = SceneFiles::verdict(&first, &second);
    assert!(verdict.same_scene, "{verdict:?}");
    assert!((verdict.scale - 1.05).abs() < 0.02, "{verdict:?}");
}

/// The SIFT verifier rejects frames of two different scenes.
#[test]
fn verifier_rejects_different_scene() {
    let directory = TemporaryFolder::create("verify_different");
    let first = SceneFiles::write_frame(&directory, "a.png", 3, &Transform::identity(), 1000);
    let second = SceneFiles::write_frame(&directory, "b.png", 4, &Transform::identity(), 1001);
    let verdict = SceneFiles::verdict(&first, &second);
    assert!(!verdict.same_scene, "{verdict:?}");
}

/// The SIFT verifier rejects a frame shifted by 20 percent of the diagonal, and reports the translation it found.
#[test]
fn verifier_rejects_large_reframing() {
    let directory = TemporaryFolder::create("verify_reframe");
    let first = SceneFiles::write_frame(&directory, "a.png", 3, &Transform::identity(), 1000);
    // 20% of the diagonal (640 px): 128 px along x and y combined is 0.2 * 640.
    let diagonal = (SceneFiles::SIZE.width as f64).hypot(SceneFiles::SIZE.height as f64);
    let shift = 0.2 * diagonal;
    let (shift_x, shift_y) = (
        shift * SceneFiles::SIZE.width as f64 / diagonal,
        shift * SceneFiles::SIZE.height as f64 / diagonal,
    );
    let second = SceneFiles::write_frame(
        &directory,
        "b.png",
        3,
        &Transform::translation(shift_x, shift_y),
        1001,
    );
    let verdict = SceneFiles::verdict(&first, &second);
    assert!(
        verdict.translation > 0.15,
        "the fabricated reframing: {verdict:?}"
    );
    assert!(!verdict.same_scene, "{verdict:?}");
}

/// Automatic grouping puts the frames of three scenes into three groups, one per scene, each in capture order (GRP-01).
#[test]
fn auto_grouping_separates_scenes_and_keeps_brackets_together() {
    let directory = TemporaryFolder::create("auto_three");
    let mut paths = Vec::new();
    for (bracket_index, seed) in [11u64, 12, 13].into_iter().enumerate() {
        paths.extend(SyntheticBracket::write_focus_bracket(
            &directory.join(format!("b{bracket_index}")),
            seed,
            5,
            1_000_000 + bracket_index as i64 * 13,
            vec![],
        ));
    }
    let groups = GroupingRun::automatic(&SceneFiles::items_of(&paths));
    assert_eq!(
        groups,
        vec![
            vec![0, 1, 2, 3, 4],
            vec![5, 6, 7, 8, 9],
            vec![10, 11, 12, 13, 14]
        ]
    );
}

/// A single frame between two brackets joins neither and stays out of every group.
#[test]
fn unmatched_item_stays_ungrouped() {
    let directory = TemporaryFolder::create("auto_single");
    let mut paths =
        SyntheticBracket::write_focus_bracket(&directory.join("a"), 21, 4, 1_000_000, vec![]);
    paths.extend(SyntheticBracket::write_focus_bracket(
        &directory.join("s"),
        22,
        1,
        1_000_009,
        vec![],
    ));
    paths.extend(SyntheticBracket::write_focus_bracket(
        &directory.join("b"),
        23,
        4,
        1_000_012,
        vec![],
    ));
    let groups = GroupingRun::automatic(&SceneFiles::items_of(&paths));
    assert_eq!(groups, vec![vec![0, 1, 2, 3], vec![5, 6, 7, 8]]);
    assert!(groups.iter().all(|group| !group.contains(&4)));
}

/// A focus sweep that magnifies the scene by 5 percent over ten frames stays one group, because each neighbouring pair stays within the verifier tolerance.
#[test]
fn focus_sweep_with_5_percent_magnification_stays_one_group() {
    let directory = TemporaryFolder::create("auto_breathing");
    let frame_count = 10;
    // Cumulative 5%: frame k is magnified by 1.05^(k / (n - 1)).
    let transforms = (0..frame_count)
        .map(|frame_index| {
            SceneFiles::about_centre_in(
                SyntheticBracket::FOCUS_BRACKET_SIZE,
                1.05f64.powf(frame_index as f64 / (frame_count - 1) as f64),
            )
        })
        .collect();
    let paths =
        SyntheticBracket::write_focus_bracket(&directory, 31, frame_count, 1_000_000, transforms);
    let groups = GroupingRun::automatic(&SceneFiles::items_of(&paths));
    assert_eq!(groups, vec![(0..frame_count as u32).collect::<Vec<_>>()]);
}

/// An edit of the capture metadata of one frame, applied to every frame from a given index on.
type MetadataEdit = fn(&mut FrameMetadata);

/// A change of camera, lens, focal length or frame size starts a new group at that frame; the same frames without the changes form one group.
#[test]
fn camera_lens_focal_or_size_change_splits_groups() {
    let directory = TemporaryFolder::create("auto_meta");
    let paths = SyntheticBracket::write_focus_bracket(&directory, 41, 15, 1_000_000, vec![]);
    let mut items = SceneFiles::items_of(&paths);
    // Each change persists from its frame on, so the sweep is cut four times.
    let edits: [(usize, MetadataEdit); 4] = [
        (3, |metadata| metadata.camera = "Other camera".into()),
        (6, |metadata| metadata.lens = "Other lens".into()),
        (9, |metadata| metadata.focal_length_millimetres = 85.0),
        (12, |metadata| {
            metadata.width += 8;
            metadata.height += 8;
        }),
    ];
    for (from, edit) in edits {
        for item in &mut items[from..] {
            edit(&mut item.metadata);
        }
    }
    // Control: without the metadata changes the sweep is one group.
    assert_eq!(
        GroupingRun::automatic(&SceneFiles::items_of(&paths)),
        vec![(0..15).collect::<Vec<u32>>()]
    );
    assert_eq!(
        GroupingRun::automatic(&items),
        vec![
            vec![0, 1, 2],
            vec![3, 4, 5],
            vec![6, 7, 8],
            vec![9, 10, 11],
            vec![12, 13, 14]
        ]
    );
}

/// Grouping reports one progress event per item, counting up to the total, and stops with `Error::Cancelled` when the token is cancelled during the first event.
#[test]
fn grouping_reports_progress_and_honours_cancel() {
    let directory = TemporaryFolder::create("auto_progress");
    let mut paths =
        SyntheticBracket::write_focus_bracket(&directory.join("a"), 51, 3, 1_000_000, vec![]);
    paths.extend(SyntheticBracket::write_focus_bracket(
        &directory.join("b"),
        52,
        3,
        1_000_010,
        vec![],
    ));
    let items = SceneFiles::items_of(&paths);
    let verifier = SiftVerifier::new();

    let events = Mutex::new(Vec::new());
    let sink = |progress: Progress| events.lock().unwrap().push(progress);
    AutomaticGrouping::run(&items, &verifier, &sink, &CancelToken::new()).unwrap();
    let events = events.into_inner().unwrap();
    assert_eq!(events.len(), items.len());
    assert!(events.windows(2).all(|pair| pair[0].done < pair[1].done));
    let last = events.last().unwrap();
    assert_eq!((last.done, last.total), (6, 6));

    let cancel = CancelToken::new();
    let stopper = cancel.clone();
    let seen = Mutex::new(0usize);
    let sink = |_: Progress| {
        *seen.lock().unwrap() += 1;
        stopper.cancel();
    };
    let result = AutomaticGrouping::run(&items, &verifier, &sink, &cancel);
    assert!(matches!(result, Err(stacker_core::Error::Cancelled)));
    assert_eq!(*seen.lock().unwrap(), 1, "no event after the cancel");
}
