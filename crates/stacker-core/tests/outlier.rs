//! Outlier detection on synthetic data (OUT-01).

use stacker_core::align::features::luminance;
use stacker_core::align::model::Transform;
use stacker_core::filter::gaussian_blur;
use stacker_core::image::{Plane, Size};
use stacker_core::outlier::tiles::tile_residuals;
use stacker_core::outlier::{Level, Metric, MetricValue};
use stacker_core::testkit::fabricate::displace_region;
use stacker_core::testkit::scene::{Scene, render};

const SIZE: Size = Size {
    width: 2000,
    height: 1333,
};

fn get(v: &[MetricValue], m: Metric) -> MetricValue {
    *v.iter().find(|x| x.metric == m).unwrap()
}

#[test]
fn tile_residuals_are_ok_for_aligned_pair() {
    let img = render(&Scene::new(8), SIZE, &Transform::identity());
    let a = luminance(&img);
    // Same content with a different focus: still aligned.
    let v = tile_residuals(&a, &gaussian_blur(&a, 1.5)).unwrap();
    assert_eq!(v.len(), 2);
    for m in &v {
        assert_eq!(m.level, Level::Ok, "{m:?}");
    }
    assert!(get(&v, Metric::TileMedianResidual).value < 0.1);
}

#[test]
fn tile_residuals_flag_displaced_region() {
    let img = render(&Scene::new(8), SIZE, &Transform::identity());
    let a = luminance(&img);
    let b = luminance(&displace_region(&img, 0.10, 40, 0));
    let v = tile_residuals(&a, &b).unwrap();
    let fraction = get(&v, Metric::TileOutlierFraction);
    assert_eq!(fraction.level, Level::Exclude, "{v:?}");
}

#[test]
fn textureless_tiles_are_not_counted() {
    let img = render(&Scene::new(8), SIZE, &Transform::identity());
    let mut a = luminance(&img);
    let w = a.width as usize;
    // The left half is flat; each side carries its own faint noise that
    // would read as large random shifts if the tiles were measured.
    let noise = |i: usize, salt: u32| {
        ((i as u32 ^ salt).wrapping_mul(2_654_435_761) >> 16) as f32 / 65536.0 * 1e-3
    };
    let mut b = a.clone();
    for y in 0..a.height as usize {
        for x in 0..w / 2 {
            let i = y * w + x;
            a.data[i] = 0.5 + noise(i, 1);
            b.data[i] = 0.5 + noise(i, 2);
        }
    }
    let v = tile_residuals(&a, &b).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(get(&v, Metric::TileOutlierFraction).value, 0.0, "{v:?}");
    assert_eq!(get(&v, Metric::TileOutlierFraction).level, Level::Ok);
    // Nothing to measure at all: no value.
    let flat = Plane::new(
        SIZE.width,
        SIZE.height,
        vec![0.5; (SIZE.width * SIZE.height) as usize],
    )
    .unwrap();
    assert!(tile_residuals(&flat, &flat).unwrap().is_empty());
}
