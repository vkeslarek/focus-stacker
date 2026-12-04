//! Photometric outlier metrics that ignore focus: both planes are reduced to
//! 1/8 scale and blurred until defocus differences are gone, then compared by
//! zero-normalised correlation and by gradient orientation.
//!
//! `b_aligned` is `b` resampled into the coordinates of `a`; samples outside
//! `b` are NaN and every NaN, and every pixel the blur spread it to, is left
//! out of the comparison.

use super::limits::*;
use super::{Level, Metric, MetricValue};
use crate::filter::{gaussian_blur, resize_area};
use crate::image::Plane;

/// Reduction before the comparison.
const REDUCTION: u32 = 8;
/// Blur applied to both planes after the reduction, in reduced pixels.
const BLUR_SIGMA: f32 = 2.5;
/// Fewer comparable pixels than this and the correlation is undefined.
const MIN_PIXELS: usize = 16;

fn lowpass(p: &Plane) -> Plane {
    let small = resize_area(
        p,
        (p.width / REDUCTION).max(1),
        (p.height / REDUCTION).max(1),
    );
    gaussian_blur(&small, BLUR_SIGMA)
}

/// ZNCC over the pixels finite in both planes; 0 when undefined.
fn zncc(a: &Plane, b: &Plane) -> f64 {
    let pairs: Vec<(f64, f64)> = a
        .data
        .iter()
        .zip(&b.data)
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(&x, &y)| (x as f64, y as f64))
        .collect();
    if pairs.len() < MIN_PIXELS {
        return 0.0;
    }
    let n = pairs.len() as f64;
    let (ma, mb) = pairs
        .iter()
        .fold((0.0, 0.0), |(sa, sb), (x, y)| (sa + x, sb + y));
    let (ma, mb) = (ma / n, mb / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        let (x, y) = (x - ma, y - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa <= 0.0 || bb <= 0.0 {
        0.0
    } else {
        ab / (aa * bb).sqrt()
    }
}

/// Central-difference gradient; NaN when a neighbour is not finite.
fn gradient(p: &Plane) -> Vec<(f32, f32)> {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut g = vec![(f32::NAN, f32::NAN); w * h];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let at = |dx: usize, dy: usize| p.data[(y + dy - 1) * w + x + dx - 1];
            g[y * w + x] = ((at(2, 1) - at(0, 1)) * 0.5, (at(1, 2) - at(1, 0)) * 0.5);
        }
    }
    g
}

/// Magnitude-weighted mean cosine of the angle between the gradients; 0 when
/// there is no gradient to compare.
fn orientation(a: &Plane, b: &Plane) -> f64 {
    let (mut dot, mut norm) = (0.0f64, 0.0f64);
    for (ga, gb) in gradient(a).into_iter().zip(gradient(b)) {
        if ga.0.is_finite() && ga.1.is_finite() && gb.0.is_finite() && gb.1.is_finite() {
            dot += (ga.0 * gb.0 + ga.1 * gb.1) as f64;
            norm += (ga.0.hypot(ga.1) * gb.0.hypot(gb.1)) as f64;
        }
    }
    if norm <= 1e-12 { 0.0 } else { dot / norm }
}

fn below(v: f64, suspect: f64, exclude: f64) -> Level {
    if v < exclude {
        Level::Exclude
    } else if v < suspect {
        Level::Suspect
    } else {
        Level::Ok
    }
}

/// ZNCC of the low-pass luma and the gradient-orientation correlation of
/// `a` and `b_aligned` (same size).
pub fn photometric(a: &Plane, b_aligned: &Plane) -> Vec<MetricValue> {
    let (la, lb) = (lowpass(a), lowpass(b_aligned));
    let z = zncc(&la, &lb);
    let o = orientation(&la, &lb);
    vec![
        MetricValue {
            metric: Metric::Zncc,
            value: z as f32,
            level: below(z, ZNCC_SUSPECT, ZNCC_EXCLUDE),
        },
        MetricValue {
            metric: Metric::GradientOrientation,
            value: o as f32,
            level: below(o, ORIENTATION_SUSPECT, ORIENTATION_EXCLUDE),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::luminance;
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};

    const SIZE: Size = Size {
        width: 1000,
        height: 750,
    };

    fn plane(seed: u64) -> Plane {
        luminance(&render(&Scene::new(seed), SIZE, &Transform::identity()))
    }

    fn get(v: &[MetricValue], m: Metric) -> MetricValue {
        *v.iter().find(|x| x.metric == m).unwrap()
    }

    #[test]
    fn photometric_is_ok_for_same_scene_with_different_focus() {
        let a = plane(21);
        for sigma in [1.0f32, 2.5, 4.0] {
            let v = photometric(&a, &gaussian_blur(&a, sigma));
            assert_eq!(v.len(), 2);
            for m in &v {
                assert_eq!(m.level, Level::Ok, "sigma {sigma}: {m:?}");
            }
        }
        // The same plane against itself is perfect.
        let v = photometric(&a, &a);
        assert!(get(&v, Metric::Zncc).value > 0.999);
        assert!(get(&v, Metric::GradientOrientation).value > 0.999);
    }

    #[test]
    fn photometric_excludes_different_scene() {
        let v = photometric(&plane(21), &plane(22));
        assert_eq!(get(&v, Metric::Zncc).level, Level::Exclude, "{v:?}");
        assert_eq!(
            get(&v, Metric::GradientOrientation).level,
            Level::Exclude,
            "{v:?}"
        );
    }

    #[test]
    fn photometric_is_gain_invariant() {
        let a = plane(21);
        let base = photometric(&a, &gaussian_blur(&a, 2.0));
        let mut b = gaussian_blur(&a, 2.0);
        b.data.iter_mut().for_each(|v| *v = *v * 1.7 + 0.15);
        let v = photometric(&a, &b);
        for m in [Metric::Zncc, Metric::GradientOrientation] {
            let (x, y) = (get(&base, m), get(&v, m));
            assert!((x.value - y.value).abs() < 1e-4, "{m:?}: {x:?} vs {y:?}");
            assert_eq!(y.level, Level::Ok);
        }
    }
}
