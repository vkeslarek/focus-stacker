//! Multi-scale focus measure: where an image is locally sharp.

use crate::image::{Plane, Rgb16, StripF32};
use rayon::prelude::*;

/// Scales of the Laplacian of Gaussian.
const SIGMAS: [f32; 2] = [1.0, 2.0];
/// Sigma of the aggregation window of the squared response.
const AGGREGATION_SIGMA: f32 = 2.5;
/// Rows above and below a strip that `FocusMeasure::of` reads: the Gaussian of
/// 2.0 (8 rows), the Laplacian (1) and the aggregation of 2.5 (10), rounded up
/// to an even number so half-resolution blocks stay aligned.
pub const FOCUS_HALO: u32 = 20;

/// The multi-scale focus measure and its noise floor.
pub struct FocusMeasure;

impl FocusMeasure {
    /// Luma of an RGB strip; a one-channel strip is returned unchanged.
    pub fn luma_strip(strip: &StripF32) -> StripF32 {
        if strip.channels == 1 {
            return strip.clone();
        }
        assert_eq!(strip.channels, 3, "luma needs one or three channels");
        let data = strip
            .data
            .par_chunks(3)
            .map(|pixel| Rgb16::luma([pixel[0], pixel[1], pixel[2]]))
            .collect();
        StripF32 {
            y0: strip.y0,
            rows: strip.rows,
            width: strip.width,
            channels: 1,
            data,
        }
    }

    /// 3 x 3 Laplacian with edge replication.
    fn laplacian(plane: &Plane) -> Plane {
        let (width, height) = (plane.width as usize, plane.height as usize);
        let mut data = vec![0.0f32; width * height];
        if width > 0 {
            data.par_chunks_mut(width).enumerate().for_each(|(y, out)| {
                let row = |row_index: isize| {
                    &plane.data[row_index.clamp(0, height as isize - 1) as usize * width..][..width]
                };
                let (up, middle, down) =
                    (row(y as isize - 1), row(y as isize), row(y as isize + 1));
                for (x, output_value) in out.iter_mut().enumerate() {
                    let (left, right) = (x.saturating_sub(1), (x + 1).min(width - 1));
                    *output_value =
                        up[x] + down[x] + middle[left] + middle[right] - 4.0 * middle[x];
                }
            });
        }
        Plane {
            width: plane.width,
            height: plane.height,
            data,
        }
    }

    /// The squared, scale-normalised Laplacian of Gaussian of `plane` at `sigma`,
    /// aggregated over a Gaussian window of sigma 2.5.
    fn response_at(plane: &Plane, sigma: f32) -> Plane {
        let mut log = Self::laplacian(&plane.gaussian_blur(sigma));
        let normaliser = sigma * sigma;
        log.data
            .par_iter_mut()
            .for_each(|value| *value = (*value * normaliser).powi(2));
        log.gaussian_blur(AGGREGATION_SIGMA)
    }

    /// Maximum over sigma 1 and 2 of the squared, scale-normalised Laplacian of
    /// Gaussian of the luma, aggregated over a Gaussian window of sigma 2.5.
    /// A pixel's value reads rows within `FOCUS_HALO` of it.
    pub fn of(luma_in: &StripF32) -> StripF32 {
        let luma = Self::luma_strip(luma_in);
        let plane = Plane {
            width: luma.width,
            height: luma.rows,
            data: luma.data,
        };
        let mut best = Self::response_at(&plane, SIGMAS[0]);
        for sigma in &SIGMAS[1..] {
            let response = Self::response_at(&plane, *sigma);
            best.data
                .par_iter_mut()
                .zip(&response.data)
                .for_each(|(best_slot, &addend)| *best_slot = best_slot.max(addend));
        }
        StripF32 {
            y0: luma.y0,
            rows: luma.rows,
            width: luma.width,
            channels: 1,
            data: best.data,
        }
    }

    /// The median of `values` (0 for an empty slice); it reorders `values`.
    fn median(values: &mut [f32]) -> f32 {
        if values.is_empty() {
            return 0.0;
        }
        let middle = values.len() / 2;
        *values.select_nth_unstable_by(middle, f32::total_cmp).1
    }

    /// The noise floor of a focus measure: the median absolute deviation of the
    /// sampled values (0 for an empty slice).
    pub fn noise_floor(values: &[f32]) -> f32 {
        let mut deviations = values.to_vec();
        let median = Self::median(&mut deviations);
        deviations.iter_mut().for_each(|x| *x = (*x - median).abs());
        Self::median(&mut deviations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::Transform;
    use crate::fusion::strips::StripPlan;
    use crate::image::Size;
    use crate::testkit::scene::Scene;

    /// Builders of the strips the focus tests measure.
    struct Strips;

    impl Strips {
        /// The luma of the test scene at `width` by `height`.
        fn scene_luma(width: u32, height: u32) -> StripF32 {
            let image = Scene::render(
                &Scene::new(3),
                Size { width, height },
                &Transform::identity(),
            );
            let data = image
                .data
                .chunks(3)
                .map(|pixel| {
                    Rgb16::luma([
                        Rgb16::unit_from_code(pixel[0]),
                        Rgb16::unit_from_code(pixel[1]),
                        Rgb16::unit_from_code(pixel[2]),
                    ])
                })
                .collect();
            StripF32::new(0, height, width, 1, data).unwrap()
        }

        /// `strip` blurred by a Gaussian of `sigma`.
        fn blurred(strip: &StripF32, sigma: f32) -> StripF32 {
            let plane = Plane::new(strip.width, strip.rows, strip.data.clone()).unwrap();
            StripF32::new(
                strip.y0,
                strip.rows,
                strip.width,
                1,
                plane.gaussian_blur(sigma).data,
            )
            .unwrap()
        }

        /// The mean of the samples of `strip`.
        fn mean(strip: &StripF32) -> f64 {
            strip.data.iter().map(|&value| value as f64).sum::<f64>() / strip.data.len() as f64
        }
    }

    /// The focus measure of a sharp image is higher than that of a blurred one, and falls as the
    /// blur grows.
    #[test]
    fn focus_measure_is_higher_on_sharp_than_blurred() {
        let sharp = Strips::scene_luma(160, 120);
        let mut previous = Strips::mean(&FocusMeasure::of(&sharp));
        assert!(previous > 0.0);
        // The more defocus, the lower the measure, pixel by pixel on average.
        for sigma in [1.0f32, 2.0, 3.0] {
            let mean = Strips::mean(&FocusMeasure::of(&Strips::blurred(&sharp, sigma)));
            assert!(
                mean < previous,
                "sigma {sigma}: {m} vs {previous}",
                m = mean
            );
            previous = mean;
        }
        // A strongly blurred image scores at least 2x below the sharp one.
        let sharp_mean = Strips::mean(&FocusMeasure::of(&sharp));
        assert!(
            previous * 2.0 < sharp_mean,
            "{previous} vs {sharp_m}",
            sharp_m = sharp_mean
        );
        // Flat input has no response at all.
        let flat = StripF32::new(0, 20, 30, 1, vec![0.4; 600]).unwrap();
        assert!(
            FocusMeasure::of(&flat)
                .data
                .iter()
                .all(|&value| value.abs() < 1e-9)
        );
    }

    /// The focus measure of a strip equals the same rows of the measure of the whole image.
    #[test]
    fn focus_measure_is_strip_invariant() {
        let whole = Strips::scene_luma(97, 301);
        let want = FocusMeasure::of(&whole);
        for rows in [2u32, 10, 64, 128] {
            let plan = StripPlan::new(rows, 2, FOCUS_HALO);
            for span in plan.strips(whole.rows) {
                let width = whole.width as usize;
                let part = StripF32::new(
                    span.load_y0,
                    span.load_rows,
                    whole.width,
                    1,
                    whole.data[span.load_y0 as usize * width..][..span.load_rows as usize * width]
                        .to_vec(),
                )
                .unwrap();
                let got = FocusMeasure::of(&part);
                let off = span.core_offset() as usize * width;
                let count = span.rows as usize * width;
                assert_eq!(
                    got.data[off..off + count],
                    want.data[span.y0 as usize * width..][..count],
                    "strip rows {rows} at {}",
                    span.y0
                );
            }
        }
    }

    /// The noise floor is the median absolute deviation, and an outlier does not move it.
    #[test]
    fn noise_floor_is_the_median_absolute_deviation() {
        assert_eq!(FocusMeasure::noise_floor(&[]), 0.0);
        // Median 3, deviations 2 1 0 1 2 -> median 1; an outlier does not move it.
        assert_eq!(FocusMeasure::noise_floor(&[1.0, 2.0, 3.0, 4.0, 5.0]), 1.0);
        assert_eq!(
            FocusMeasure::noise_floor(&[1.0, 2.0, 3.0, 4.0, 1000.0]),
            1.0
        );
    }
}
