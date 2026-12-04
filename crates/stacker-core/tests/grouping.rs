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
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SIZE: Size = Size {
    width: 512,
    height: 384,
};

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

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
    let dir = temp_dir("verify_scale");
    let a = write_frame(&dir, "a.png", 3, &Transform::identity(), 1000);
    let b = write_frame(&dir, "b.png", 3, &about_centre(1.05, 0.0, 0.0), 1001);
    let v = verdict(&a, &b);
    assert!(v.same_scene, "{v:?}");
    assert!((v.scale - 1.05).abs() < 0.02, "{v:?}");
}

#[test]
fn verifier_rejects_different_scene() {
    let dir = temp_dir("verify_different");
    let a = write_frame(&dir, "a.png", 3, &Transform::identity(), 1000);
    let b = write_frame(&dir, "b.png", 4, &Transform::identity(), 1001);
    let v = verdict(&a, &b);
    assert!(!v.same_scene, "{v:?}");
}

#[test]
fn verifier_rejects_large_reframing() {
    let dir = temp_dir("verify_reframe");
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
