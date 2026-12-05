//! Multi-scale focus measure: where an image is locally sharp.

use crate::image::{Plane, Rgb16, StripF32};
use rayon::prelude::*;

/// Scales of the Laplacian of Gaussian.
const SIGMAS: [f32; 2] = [1.0, 2.0];
/// Sigma of the aggregation window of the squared response.
const AGGREGATION_SIGMA: f32 = 2.5;
/// Rows above and below a strip that `focus_measure` reads: the Gaussian of
/// 2.0 (8 rows), the Laplacian (1) and the aggregation of 2.5 (10), rounded up
/// to an even number so half-resolution blocks stay aligned.
pub const FOCUS_HALO: u32 = 20;

/// Luma of an RGB strip; a one-channel strip is returned unchanged.
pub fn luma_strip(s: &StripF32) -> StripF32 {
    if s.channels == 1 {
        return s.clone();
    }
    assert_eq!(s.channels, 3, "luma needs one or three channels");
    let data = s
        .data
        .par_chunks(3)
        .map(|p| Rgb16::luma([p[0], p[1], p[2]]))
        .collect();
    StripF32 {
        y0: s.y0,
        rows: s.rows,
        width: s.width,
        channels: 1,
        data,
    }
}

/// 3 x 3 Laplacian with edge replication.
fn laplacian(p: &Plane) -> Plane {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut data = vec![0.0f32; w * h];
    if w > 0 {
        data.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
            let row = |yy: isize| &p.data[yy.clamp(0, h as isize - 1) as usize * w..][..w];
            let (up, mid, down) = (row(y as isize - 1), row(y as isize), row(y as isize + 1));
            for (x, o) in out.iter_mut().enumerate() {
                let (l, r) = (x.saturating_sub(1), (x + 1).min(w - 1));
                *o = up[x] + down[x] + mid[l] + mid[r] - 4.0 * mid[x];
            }
        });
    }
    Plane {
        width: p.width,
        height: p.height,
        data,
    }
}

/// Maximum over sigma 1 and 2 of the squared, scale-normalised Laplacian of
/// Gaussian of the luma, aggregated over a Gaussian window of sigma 2.5.
/// A pixel's value reads rows within `FOCUS_HALO` of it.
pub fn focus_measure(luma_in: &StripF32) -> StripF32 {
    let l = luma_strip(luma_in);
    let plane = Plane {
        width: l.width,
        height: l.rows,
        data: l.data,
    };
    let mut best: Option<Plane> = None;
    for sigma in SIGMAS {
        let mut log = laplacian(&plane.gaussian_blur(sigma));
        let norm = sigma * sigma;
        log.data
            .par_iter_mut()
            .for_each(|v| *v = (*v * norm).powi(2));
        let agg = log.gaussian_blur(AGGREGATION_SIGMA);
        best = Some(match best {
            None => agg,
            Some(mut b) => {
                b.data
                    .par_iter_mut()
                    .zip(&agg.data)
                    .for_each(|(b, &a)| *b = b.max(a));
                b
            }
        });
    }
    let best = best.expect("at least one scale");
    StripF32 {
        y0: l.y0,
        rows: l.rows,
        width: l.width,
        channels: 1,
        data: best.data,
    }
}

/// The noise floor of a focus measure: the median absolute deviation of the
/// sampled values (0 for an empty slice).
pub fn noise_floor(values: &[f32]) -> f32 {
    fn median(v: &mut [f32]) -> f32 {
        if v.is_empty() {
            return 0.0;
        }
        let mid = v.len() / 2;
        *v.select_nth_unstable_by(mid, f32::total_cmp).1
    }
    let mut v = values.to_vec();
    let m = median(&mut v);
    v.iter_mut().for_each(|x| *x = (*x - m).abs());
    median(&mut v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::Transform;
    use crate::fusion::strips::StripPlan;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};

    fn scene_luma(width: u32, height: u32) -> StripF32 {
        let img = render(
            &Scene::new(3),
            Size { width, height },
            &Transform::identity(),
        );
        let data = img
            .data
            .chunks(3)
            .map(|p| {
                Rgb16::luma([
                    Rgb16::unit_from_code(p[0]),
                    Rgb16::unit_from_code(p[1]),
                    Rgb16::unit_from_code(p[2]),
                ])
            })
            .collect();
        StripF32::new(0, height, width, 1, data).unwrap()
    }

    fn blurred(s: &StripF32, sigma: f32) -> StripF32 {
        let p = Plane::new(s.width, s.rows, s.data.clone()).unwrap();
        StripF32::new(s.y0, s.rows, s.width, 1, p.gaussian_blur(sigma).data).unwrap()
    }

    fn mean(s: &StripF32) -> f64 {
        s.data.iter().map(|&v| v as f64).sum::<f64>() / s.data.len() as f64
    }

    #[test]
    fn focus_measure_is_higher_on_sharp_than_blurred() {
        let sharp = scene_luma(160, 120);
        let mut previous = mean(&focus_measure(&sharp));
        assert!(previous > 0.0);
        // The more defocus, the lower the measure, pixel by pixel on average.
        for sigma in [1.0f32, 2.0, 3.0] {
            let m = mean(&focus_measure(&blurred(&sharp, sigma)));
            assert!(m < previous, "sigma {sigma}: {m} vs {previous}");
            previous = m;
        }
        // A strongly blurred image scores at least 2x below the sharp one.
        let sharp_m = mean(&focus_measure(&sharp));
        assert!(previous * 2.0 < sharp_m, "{previous} vs {sharp_m}");
        // Flat input has no response at all.
        let flat = StripF32::new(0, 20, 30, 1, vec![0.4; 600]).unwrap();
        assert!(focus_measure(&flat).data.iter().all(|&v| v.abs() < 1e-9));
    }

    #[test]
    fn focus_measure_is_strip_invariant() {
        let whole = scene_luma(97, 301);
        let want = focus_measure(&whole);
        for rows in [2u32, 10, 64, 128] {
            let plan = StripPlan::new(rows, 2, FOCUS_HALO);
            for span in plan.strips(whole.rows) {
                let w = whole.width as usize;
                let part = StripF32::new(
                    span.load_y0,
                    span.load_rows,
                    whole.width,
                    1,
                    whole.data[span.load_y0 as usize * w..][..span.load_rows as usize * w].to_vec(),
                )
                .unwrap();
                let got = focus_measure(&part);
                let off = span.core_offset() as usize * w;
                let n = span.rows as usize * w;
                assert_eq!(
                    got.data[off..off + n],
                    want.data[span.y0 as usize * w..][..n],
                    "strip rows {rows} at {}",
                    span.y0
                );
            }
        }
    }

    #[test]
    fn noise_floor_is_the_median_absolute_deviation() {
        assert_eq!(noise_floor(&[]), 0.0);
        // Median 3, deviations 2 1 0 1 2 -> median 1; an outlier does not move it.
        assert_eq!(noise_floor(&[1.0, 2.0, 3.0, 4.0, 5.0]), 1.0);
        assert_eq!(noise_floor(&[1.0, 2.0, 3.0, 4.0, 1000.0]), 1.0);
    }
}
