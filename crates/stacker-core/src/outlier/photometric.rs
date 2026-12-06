//! Photometric outlier metrics that ignore focus: both planes are reduced to
//! 1/8 scale and blurred until defocus differences are gone, then compared by
//! zero-normalised correlation and by gradient orientation.
//!
//! `b_aligned` is `b` resampled into the coordinates of `a`; samples outside
//! `b` are NaN and every NaN, and every pixel the blur spread it to, is left
//! out of the comparison.

use super::limits::*;
use super::{Level, Metric, MetricValue};
use crate::image::Plane;

/// Reduction before the comparison.
const REDUCTION: u32 = 8;
/// Blur applied to both planes after the reduction, in reduced pixels.
const BLUR_SIGMA: f32 = 2.5;
/// Fewer comparable pixels than this and the correlation is undefined.
const MINIMUM_PIXELS: usize = 16;

/// The two planes of one pair after the reduction and the blur, and the
/// metrics measured on them.
pub struct PhotometricMetrics {
    /// The reduced and blurred plane `a`.
    reference: Plane,
    /// The reduced and blurred plane `b_aligned`.
    aligned: Plane,
}

impl PhotometricMetrics {
    /// `plane` reduced and blurred until defocus differences are gone.
    fn lowpass(plane: &Plane) -> Plane {
        let small = plane.resize_area(
            (plane.width / REDUCTION).max(1),
            (plane.height / REDUCTION).max(1),
        );
        small.gaussian_blur(BLUR_SIGMA)
    }

    /// ZNCC over the pixels finite in both planes; 0 when undefined.
    fn zncc(&self) -> f64 {
        let pairs: Vec<(f64, f64)> = self
            .reference
            .data
            .iter()
            .zip(&self.aligned.data)
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(&x, &y)| (x as f64, y as f64))
            .collect();
        if pairs.len() < MINIMUM_PIXELS {
            return 0.0;
        }
        let count = pairs.len() as f64;
        let (reference_mean, aligned_mean) = pairs
            .iter()
            .fold((0.0, 0.0), |(reference_sum, aligned_sum), (x, y)| {
                (reference_sum + x, aligned_sum + y)
            });
        let (reference_mean, aligned_mean) = (reference_mean / count, aligned_mean / count);
        let (mut cross_energy, mut reference_energy, mut aligned_energy) = (0.0, 0.0, 0.0);
        for (x, y) in pairs {
            let (x, y) = (x - reference_mean, y - aligned_mean);
            cross_energy += x * y;
            reference_energy += x * x;
            aligned_energy += y * y;
        }
        if reference_energy <= 0.0 || aligned_energy <= 0.0 {
            0.0
        } else {
            cross_energy / (reference_energy * aligned_energy).sqrt()
        }
    }

    /// Central-difference gradient of `plane`; NaN when a neighbour is not finite.
    fn gradient(plane: &Plane) -> Vec<(f32, f32)> {
        let (width, height) = (plane.width as usize, plane.height as usize);
        let mut slopes = vec![(f32::NAN, f32::NAN); width * height];
        for y in 1..height.saturating_sub(1) {
            for x in 1..width.saturating_sub(1) {
                let at = |offset_x: usize, offset_y: usize| {
                    plane.data[(y + offset_y - 1) * width + x + offset_x - 1]
                };
                slopes[y * width + x] = ((at(2, 1) - at(0, 1)) * 0.5, (at(1, 2) - at(1, 0)) * 0.5);
            }
        }
        slopes
    }

    /// Magnitude-weighted mean cosine of the angle between the gradients; 0 when
    /// there is no gradient to compare.
    fn orientation(&self) -> f64 {
        let (mut dot, mut magnitude) = (0.0f64, 0.0f64);
        for (reference_gradient, aligned_gradient) in Self::gradient(&self.reference)
            .into_iter()
            .zip(Self::gradient(&self.aligned))
        {
            if reference_gradient.0.is_finite()
                && reference_gradient.1.is_finite()
                && aligned_gradient.0.is_finite()
                && aligned_gradient.1.is_finite()
            {
                dot += (reference_gradient.0 * aligned_gradient.0
                    + reference_gradient.1 * aligned_gradient.1) as f64;
                magnitude += (reference_gradient.0.hypot(reference_gradient.1)
                    * aligned_gradient.0.hypot(aligned_gradient.1))
                    as f64;
            }
        }
        if magnitude <= 1e-12 {
            0.0
        } else {
            dot / magnitude
        }
    }

    /// ZNCC of the low-pass luma and the gradient-orientation correlation of
    /// `reference` and `target_aligned` (same size).
    pub fn of(reference: &Plane, target_aligned: &Plane) -> Vec<MetricValue> {
        let metrics = PhotometricMetrics {
            reference: Self::lowpass(reference),
            aligned: Self::lowpass(target_aligned),
        };
        let correlation = metrics.zncc();
        let orientation = metrics.orientation();
        vec![
            MetricValue {
                metric: Metric::Zncc,
                value: correlation as f32,
                level: Level::below(correlation, ZNCC_SUSPECT, ZNCC_EXCLUDE),
            },
            MetricValue {
                metric: Metric::GradientOrientation,
                value: orientation as f32,
                level: Level::below(orientation, ORIENTATION_SUSPECT, ORIENTATION_EXCLUDE),
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::FeatureDetector;
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::Scene;

    /// The frame size of the synthetic scenes of these tests.
    const SIZE: Size = Size {
        width: 1000,
        height: 750,
    };

    /// The planes and rows the photometric tests compare.
    struct Samples;

    impl Samples {
        /// The luminance of the scene `seed`, rendered without a transform.
        fn plane(seed: u64) -> Plane {
            FeatureDetector::luminance(&Scene::render(
                &Scene::new(seed),
                SIZE,
                &Transform::identity(),
            ))
        }

        /// The row of `metric`; the test fails when the rows lack it.
        fn get(values: &[MetricValue], metric: Metric) -> MetricValue {
            *values.iter().find(|x| x.metric == metric).unwrap()
        }
    }

    /// The same scene at a different focus is Ok.
    #[test]
    fn photometric_is_ok_for_same_scene_with_different_focus() {
        let reference = Samples::plane(21);
        for sigma in [1.0f32, 2.5, 4.0] {
            let values = PhotometricMetrics::of(&reference, &reference.gaussian_blur(sigma));
            assert_eq!(values.len(), 2);
            for metric in &values {
                assert_eq!(metric.level, Level::Ok, "sigma {sigma}: {m:?}", m = metric);
            }
        }
        // The same plane against itself is perfect.
        let values = PhotometricMetrics::of(&reference, &reference);
        assert!(Samples::get(&values, Metric::Zncc).value > 0.999);
        assert!(Samples::get(&values, Metric::GradientOrientation).value > 0.999);
    }

    /// A different scene is excluded.
    #[test]
    fn photometric_excludes_different_scene() {
        let values = PhotometricMetrics::of(&Samples::plane(21), &Samples::plane(22));
        assert_eq!(
            Samples::get(&values, Metric::Zncc).level,
            Level::Exclude,
            "{v:?}",
            v = values
        );
        assert_eq!(
            Samples::get(&values, Metric::GradientOrientation).level,
            Level::Exclude,
            "{v:?}",
            v = values
        );
    }

    /// A change of gain does not change the level.
    #[test]
    fn photometric_is_gain_invariant() {
        let reference = Samples::plane(21);
        let base = PhotometricMetrics::of(&reference, &reference.gaussian_blur(2.0));
        let mut target = reference.gaussian_blur(2.0);
        target
            .data
            .iter_mut()
            .for_each(|values| *values = *values * 1.7 + 0.15);
        let values = PhotometricMetrics::of(&reference, &target);
        for metric in [Metric::Zncc, Metric::GradientOrientation] {
            let (x, y) = (Samples::get(&base, metric), Samples::get(&values, metric));
            assert!(
                (x.value - y.value).abs() < 1e-4,
                "{m:?}: {x:?} vs {y:?}",
                m = metric
            );
            assert_eq!(y.level, Level::Ok);
        }
    }
}
