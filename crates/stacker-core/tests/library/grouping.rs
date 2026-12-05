//! Automatic grouping on synthetic scenes written to image files (GRP-01).

use stacker_core::align::model::Transform;
use stacker_core::grouping::GroupingItem;
use stacker_core::grouping::verify::{PairVerifier, SiftVerifier};
use stacker_core::image::Size;
use stacker_core::io::meta::read_meta;
use stacker_core::io::thumb::load_thumbnail;
use stacker_core::library::ItemId;
use stacker_core::testkit::files;
use stacker_core::testkit::scene::{Scene, render};
use stacker_core_fixtures::{GroupingRun, SyntheticBracket, TemporaryFolder};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SIZE: Size = Size {
    width: 512,
    height: 384,
};

/// Writes `scene` seen through `t` as `name` with the given capture time.
fn write_frame(dir: &Path, name: &str, scene: u64, t: &Transform, time: i64) -> PathBuf {
    let path = dir.join(name);
    files::write_image(&path, &render(&Scene::new(scene), SIZE, t)).unwrap();
    files::set_mtime(&path, time).unwrap();
    path
}

fn item(id: u32, path: &Path) -> GroupingItem {
    GroupingItem {
        id: ItemId(id),
        path: path.to_path_buf(),
        meta: read_meta(path).unwrap(),
        thumb: Arc::new(load_thumbnail(path, 256).unwrap()),
    }
}

/// Scale about the image centre, then shift.
fn about_centre(scale: f64, dx: f64, dy: f64) -> Transform {
    let c = Transform::translation(SIZE.width as f64 / 2.0, SIZE.height as f64 / 2.0);
    Transform::translation(dx, dy)
        .compose(&c)
        .compose(&Transform::similarity(scale, 0.0, 0.0, 0.0))
        .compose(&c.inverse())
}

fn verdict(a: &Path, b: &Path) -> stacker_core::grouping::verify::PairVerdict {
    SiftVerifier::new()
        .same_scene(&item(0, a), &item(1, b))
        .unwrap()
}

#[test]
fn verifier_accepts_same_scene_with_5_percent_scale() {
    let dir = TemporaryFolder::create("verify_scale");
    let a = write_frame(&dir, "a.png", 3, &Transform::identity(), 1000);
    let b = write_frame(&dir, "b.png", 3, &about_centre(1.05, 0.0, 0.0), 1001);
    let v = verdict(&a, &b);
    assert!(v.same_scene, "{v:?}");
    assert!((v.scale - 1.05).abs() < 0.02, "{v:?}");
}

#[test]
fn verifier_rejects_different_scene() {
    let dir = TemporaryFolder::create("verify_different");
    let a = write_frame(&dir, "a.png", 3, &Transform::identity(), 1000);
    let b = write_frame(&dir, "b.png", 4, &Transform::identity(), 1001);
    let v = verdict(&a, &b);
    assert!(!v.same_scene, "{v:?}");
}

#[test]
fn verifier_rejects_large_reframing() {
    let dir = TemporaryFolder::create("verify_reframe");
    let a = write_frame(&dir, "a.png", 3, &Transform::identity(), 1000);
    // 20% of the diagonal (640 px): 128 px along x and y combined is 0.2 * 640.
    let diagonal = (SIZE.width as f64).hypot(SIZE.height as f64);
    let shift = 0.2 * diagonal;
    let (dx, dy) = (
        shift * SIZE.width as f64 / diagonal,
        shift * SIZE.height as f64 / diagonal,
    );
    let b = write_frame(&dir, "b.png", 3, &Transform::translation(dx, dy), 1001);
    let v = verdict(&a, &b);
    assert!(v.translation > 0.15, "the fabricated reframing: {v:?}");
    assert!(!v.same_scene, "{v:?}");
}

// --- automatic grouping ---

use stacker_core::grouping::group_automatically;
use stacker_core::io::meta::FrameMeta;
use stacker_core::jobs::{CancelToken, Progress};
use std::sync::Mutex;

fn items_of(paths: &[PathBuf]) -> Vec<GroupingItem> {
    paths
        .iter()
        .enumerate()
        .map(|(i, p)| item(i as u32, p))
        .collect()
}

#[test]
fn auto_grouping_separates_scenes_and_keeps_brackets_together() {
    let dir = TemporaryFolder::create("auto_three");
    let mut paths = Vec::new();
    for (b, seed) in [11u64, 12, 13].into_iter().enumerate() {
        paths.extend(SyntheticBracket::write_focus_bracket(
            &dir.join(format!("b{b}")),
            seed,
            5,
            1_000_000 + b as i64 * 13,
            vec![],
        ));
    }
    let groups = GroupingRun::automatic(&items_of(&paths));
    assert_eq!(
        groups,
        vec![
            vec![0, 1, 2, 3, 4],
            vec![5, 6, 7, 8, 9],
            vec![10, 11, 12, 13, 14]
        ]
    );
}

#[test]
fn unmatched_item_stays_ungrouped() {
    let dir = TemporaryFolder::create("auto_single");
    let mut paths = SyntheticBracket::write_focus_bracket(&dir.join("a"), 21, 4, 1_000_000, vec![]);
    paths.extend(SyntheticBracket::write_focus_bracket(
        &dir.join("s"),
        22,
        1,
        1_000_009,
        vec![],
    ));
    paths.extend(SyntheticBracket::write_focus_bracket(
        &dir.join("b"),
        23,
        4,
        1_000_012,
        vec![],
    ));
    let groups = GroupingRun::automatic(&items_of(&paths));
    assert_eq!(groups, vec![vec![0, 1, 2, 3], vec![5, 6, 7, 8]]);
    assert!(groups.iter().all(|g| !g.contains(&4)));
}

#[test]
fn focus_sweep_with_5_percent_magnification_stays_one_group() {
    let dir = TemporaryFolder::create("auto_breathing");
    let n = 10;
    // Cumulative 5%: frame k is magnified by 1.05^(k / (n - 1)).
    let transforms = (0..n)
        .map(|k| {
            about_centre_in(
                SyntheticBracket::FOCUS_BRACKET_SIZE,
                1.05f64.powf(k as f64 / (n - 1) as f64),
            )
        })
        .collect();
    let paths = SyntheticBracket::write_focus_bracket(&dir, 31, n, 1_000_000, transforms);
    let groups = GroupingRun::automatic(&items_of(&paths));
    assert_eq!(groups, vec![(0..n as u32).collect::<Vec<_>>()]);
}

fn about_centre_in(size: Size, scale: f64) -> Transform {
    let c = Transform::translation(size.width as f64 / 2.0, size.height as f64 / 2.0);
    c.compose(&Transform::similarity(scale, 0.0, 0.0, 0.0))
        .compose(&c.inverse())
}

type MetaEdit = fn(&mut FrameMeta);

#[test]
fn camera_lens_focal_or_size_change_splits_groups() {
    let dir = TemporaryFolder::create("auto_meta");
    let paths = SyntheticBracket::write_focus_bracket(&dir, 41, 15, 1_000_000, vec![]);
    let mut items = items_of(&paths);
    // Each change persists from its frame on, so the sweep is cut four times.
    let edits: [(usize, MetaEdit); 4] = [
        (3, |m| m.camera = "Other camera".into()),
        (6, |m| m.lens = "Other lens".into()),
        (9, |m| m.focal_length_mm = 85.0),
        (12, |m| {
            m.width += 8;
            m.height += 8;
        }),
    ];
    for (from, edit) in edits {
        for item in &mut items[from..] {
            edit(&mut item.meta);
        }
    }
    // Control: without the metadata changes the sweep is one group.
    assert_eq!(
        GroupingRun::automatic(&items_of(&paths)),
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

#[test]
fn grouping_reports_progress_and_honours_cancel() {
    let dir = TemporaryFolder::create("auto_progress");
    let mut paths = SyntheticBracket::write_focus_bracket(&dir.join("a"), 51, 3, 1_000_000, vec![]);
    paths.extend(SyntheticBracket::write_focus_bracket(
        &dir.join("b"),
        52,
        3,
        1_000_010,
        vec![],
    ));
    let items = items_of(&paths);
    let verifier = SiftVerifier::new();

    let events = Mutex::new(Vec::new());
    let sink = |p: Progress| events.lock().unwrap().push(p);
    group_automatically(&items, &verifier, &sink, &CancelToken::new()).unwrap();
    let events = events.into_inner().unwrap();
    assert_eq!(events.len(), items.len());
    assert!(events.windows(2).all(|w| w[0].done < w[1].done));
    let last = events.last().unwrap();
    assert_eq!((last.done, last.total), (6, 6));

    let cancel = CancelToken::new();
    let stopper = cancel.clone();
    let seen = Mutex::new(0usize);
    let sink = |_: Progress| {
        *seen.lock().unwrap() += 1;
        stopper.cancel();
    };
    let result = group_automatically(&items, &verifier, &sink, &cancel);
    assert!(matches!(result, Err(stacker_core::Error::Cancelled)));
    assert_eq!(*seen.lock().unwrap(), 1, "no event after the cancel");
}
