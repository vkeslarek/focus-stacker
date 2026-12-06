//! The guided filter of He, Sun & Tang 2013 with box filters, after a
//! pull-push fill of the holes.

use super::regularise::{DepthPlane, DepthRegulariser};
use crate::image::Plane;

/// The guided filter, with its regularisation.
#[derive(Clone, Copy, Debug)]
pub struct GuidedRegulariser {
    /// Regularisation of the local linear model, in squared guide units.
    pub epsilon: f32,
}

impl Default for GuidedRegulariser {
    fn default() -> Self {
        Self { epsilon: 1e-3 }
    }
}

impl GuidedRegulariser {
    /// The plane of `f(x, y)` over the samples of `first` and `second`.
    fn zip_map(first: &Plane, second: &Plane, combine: impl Fn(f32, f32) -> f32) -> Plane {
        Plane {
            width: first.width,
            height: first.height,
            data: first
                .data
                .iter()
                .zip(&second.data)
                .map(|(&x, &y)| combine(x, y))
                .collect(),
        }
    }

    /// The mean of the samples of `plane`, accumulated in `f64`.
    fn mean_of(plane: &Plane) -> f32 {
        (plane.data.iter().map(|&value| value as f64).sum::<f64>() / plane.data.len().max(1) as f64)
            as f32
    }

    /// `plane` with its mean removed, and that mean.
    fn centred(plane: &Plane) -> (Plane, f32) {
        let mean = Self::mean_of(plane);
        let centred = Plane {
            data: plane.data.iter().map(|value| value - mean).collect(),
            ..plane.clone()
        };
        (centred, mean)
    }
}

impl DepthRegulariser for GuidedRegulariser {
    fn smooth(&self, plane: &Plane, guide: &Plane, radius_pixels: f32) -> Plane {
        let radius = radius_pixels.round().max(1.0) as u32;
        // The filter commutes with adding a constant; centring keeps
        // float error out of the covariance of near-constant inputs.
        let (centred_guide, _) = Self::centred(guide);
        let (centred_plane, plane_mean) = Self::centred(plane);
        let ones = Plane {
            width: centred_guide.width,
            height: centred_guide.height,
            data: vec![1.0; centred_guide.data.len()],
        };
        let count = ones.box_sum(radius);
        let mean = |x: &Plane| Self::zip_map(&x.box_sum(radius), &count, |sum, area| sum / area);
        let (mean_of_guide, mean_of_plane) = (mean(&centred_guide), mean(&centred_plane));
        let mean_of_cross = mean(&Self::zip_map(
            &centred_guide,
            &centred_plane,
            |first, second| first * second,
        ));
        let mean_of_guide_squared = mean(&Self::zip_map(
            &centred_guide,
            &centred_guide,
            |first, second| first * second,
        ));
        let slope = Plane {
            width: centred_guide.width,
            height: centred_guide.height,
            data: (0..centred_guide.data.len())
                .map(|index| {
                    let covariance = mean_of_cross.data[index]
                        - mean_of_guide.data[index] * mean_of_plane.data[index];
                    let variance = mean_of_guide_squared.data[index]
                        - mean_of_guide.data[index] * mean_of_guide.data[index];
                    covariance / (variance.max(0.0) + self.epsilon)
                })
                .collect(),
        };
        let offset = Self::zip_map(
            &mean_of_plane,
            &Self::zip_map(&slope, &mean_of_guide, |slope, mean_guide_value| {
                slope * mean_guide_value
            }),
            |plane_mean_value, slope_mean| plane_mean_value - slope_mean,
        );
        let (mean_slope, mean_offset) = (mean(&slope), mean(&offset));
        Plane {
            width: centred_guide.width,
            height: centred_guide.height,
            data: (0..centred_guide.data.len())
                .map(|index| {
                    mean_slope.data[index] * centred_guide.data[index]
                        + mean_offset.data[index]
                        + plane_mean
                })
                .collect(),
        }
    }

    fn regularise(
        &self,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_pixels: f32,
    ) -> Plane {
        self.smooth(
            &DepthPlane::pull_push_fill(depth, confidence),
            guide,
            radius_pixels,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The width of the test planes.
    const WIDTH: usize = 64;
    /// The height of the test planes.
    const HEIGHT: usize = 48;

    /// Builders of the planes the filter tests start from.
    struct Planes;

    impl Planes {
        /// A `WIDTH` by `HEIGHT` plane whose value at `(x, y)` is `f(x, y)`.
        fn plane(value_at: impl Fn(usize, usize) -> f32) -> Plane {
            Plane::new(
                WIDTH as u32,
                HEIGHT as u32,
                (0..WIDTH * HEIGHT)
                    .map(|index| value_at(index % WIDTH, index / WIDTH))
                    .collect(),
            )
            .unwrap()
        }
    }

    /// A constant input stays constant.
    #[test]
    fn guided_preserves_constant_input() {
        let depth = Planes::plane(|_, _| 3.0);
        let confidence = Planes::plane(|_, _| 1.0);
        // A textured guide: weights vary but a constant stays constant.
        let guide = Planes::plane(|x, y| ((x * 7 + y * 13) % 17) as f32 / 17.0);
        for radius in [1.0f32, 8.0, 32.0] {
            let out = GuidedRegulariser::default().regularise(&depth, &confidence, &guide, radius);
            let worst = out
                .data
                .iter()
                .map(|value| (value - 3.0).abs())
                .fold(0.0, f32::max);
            assert!(worst < 1e-4, "radius {radius}: {worst}");
        }
    }

    /// A hole of zero confidence is filled from its surroundings.
    #[test]
    fn guided_fills_zero_confidence_hole_from_surroundings() {
        let hole = |x: usize, y: usize| (20..44).contains(&x) && (14..34).contains(&y);
        let depth = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 5.0 });
        let confidence = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 1.0 });
        let guide = Planes::plane(|_, _| 0.5);
        let out = GuidedRegulariser::default().regularise(&depth, &confidence, &guide, 4.0);
        for (index, value) in out.data.iter().enumerate() {
            assert!(
                (value - 5.0).abs() < 0.01,
                "({}, {}): {v}",
                index % WIDTH,
                index / WIDTH,
                v = value
            );
        }
    }

    /// A step at an edge of the guide stays, and the areas on each side are smoothed.
    #[test]
    fn guided_keeps_step_at_guide_edge_and_smooths_inside() {
        let edge = WIDTH / 2;
        let noise = |x: usize, y: usize| {
            let hash = ((x * 73_856_093) ^ (y * 19_349_663)).wrapping_mul(2_654_435_761) >> 16;
            (hash % 1000) as f32 / 1000.0 - 0.5
        };
        let depth = Planes::plane(|x, y| if x < edge { 0.0 } else { 10.0 } + noise(x, y));
        let confidence = Planes::plane(|_, _| 1.0);
        let guide = Planes::plane(|x, _| if x < edge { 0.2 } else { 0.8 });
        let out = GuidedRegulariser::default().regularise(&depth, &confidence, &guide, 6.0);
        // The step across the guide edge keeps at least 80% of its height.
        let mean_columns = |plane: &Plane, columns: std::ops::Range<usize>| {
            let mut sum = 0.0;
            let mut count = 0.0;
            for y in 8..HEIGHT - 8 {
                for x in columns.clone() {
                    sum += plane.data[y * WIDTH + x] as f64;
                    count += 1.0;
                }
            }
            sum / count
        };
        let step = mean_columns(&out, edge..edge + 2) - mean_columns(&out, edge - 2..edge);
        assert!(step >= 8.0, "step {step}");
        // The noise variance inside each side falls at least fivefold.
        let variance = |plane: &Plane, columns: std::ops::Range<usize>| {
            let mean = mean_columns(plane, columns.clone());
            let mut sum = 0.0;
            let mut count = 0.0;
            for y in 8..HEIGHT - 8 {
                for x in columns.clone() {
                    sum += (plane.data[y * WIDTH + x] as f64 - mean).powi(2);
                    count += 1.0;
                }
            }
            sum / count
        };
        for side in [8..edge - 8, edge + 8..WIDTH - 8] {
            let (before, after) = (variance(&depth, side.clone()), variance(&out, side));
            assert!(after * 5.0 <= before, "variance {before} -> {after}");
        }
    }
}
