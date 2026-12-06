//! The fast global smoother of Min et al. 2014: a weighted-least-squares
//! smoothing solved as alternating one-dimensional tridiagonal systems.

use super::regularise::{DepthPlane, DepthRegulariser};
use crate::image::Plane;
use rayon::prelude::*;

/// The fast global smoother, with its two parameters.
#[derive(Clone, Copy, Debug)]
pub struct FgsRegulariser {
    /// Guide difference that cuts the smoothing weight to 1/e.
    pub sigma_colour: f32,
    /// Horizontal-plus-vertical rounds.
    pub iterations: u32,
}

impl Default for FgsRegulariser {
    fn default() -> Self {
        Self {
            sigma_colour: 0.05,
            iterations: 3,
        }
    }
}

impl FgsRegulariser {
    /// The transpose of `plane`.
    fn transpose(plane: &Plane) -> Plane {
        let (width, height) = (plane.width as usize, plane.height as usize);
        let mut data = vec![0.0; width * height];
        if height > 0 {
            data.par_chunks_mut(height)
                .enumerate()
                .for_each(|(x, column)| {
                    for (y, value) in column.iter_mut().enumerate() {
                        *value = plane.data[y * width + x];
                    }
                });
        }
        Plane {
            width: plane.height,
            height: plane.width,
            data,
        }
    }

    /// Weights between each pixel and its right neighbour (`width - 1` per row).
    fn edge_weights(&self, guide: &Plane) -> Vec<f32> {
        let width = guide.width as usize;
        if width < 2 {
            return Vec::new();
        }
        guide
            .data
            .par_chunks(width)
            .flat_map_iter(|row| {
                row.windows(2)
                    .map(|pair| (-(pair[1] - pair[0]).abs() / self.sigma_colour).exp())
            })
            .collect()
    }

    /// Solves `(I + lambda * L) u = f` along every row, `L` the weighted path
    /// Laplacian of the row (Thomas algorithm).
    fn solve_rows(field: &Plane, weights: &[f32], lambda: f32) -> Plane {
        let width = field.width as usize;
        let mut out = field.clone();
        if width < 2 {
            return out;
        }
        out.data
            .par_chunks_mut(width)
            .zip(weights.par_chunks(width - 1))
            .for_each(|(row, row_weights)| {
                // Forward elimination: row i has lower -lambda*wt[i-1], upper -lambda*wt[i].
                let mut upper_prime = vec![0.0f32; width];
                let mut right_prime = vec![0.0f32; width];
                for position in 0..width {
                    let lower = if position > 0 {
                        lambda * row_weights[position - 1]
                    } else {
                        0.0
                    };
                    let upper = if position + 1 < width {
                        lambda * row_weights[position]
                    } else {
                        0.0
                    };
                    let diagonal = 1.0 + lower + upper;
                    let (previous_upper, previous_right) = if position == 0 {
                        (0.0, 0.0)
                    } else {
                        (upper_prime[position - 1], right_prime[position - 1])
                    };
                    let denominator = diagonal + lower * previous_upper;
                    upper_prime[position] = -upper / denominator;
                    right_prime[position] = (row[position] + lower * previous_right) / denominator;
                }
                row[width - 1] = right_prime[width - 1];
                for position in (0..width - 1).rev() {
                    row[position] =
                        right_prime[position] - upper_prime[position] * row[position + 1];
                }
            });
        out
    }
}

impl DepthRegulariser for FgsRegulariser {
    fn smooth(&self, plane: &Plane, guide: &Plane, radius_pixels: f32) -> Plane {
        let pass_total = self.iterations.max(1);
        let lambda = radius_pixels.max(0.0).powi(2);
        let horizontal_weights = self.edge_weights(guide);
        let guide_transposed = Self::transpose(guide);
        let vertical_weights = self.edge_weights(&guide_transposed);
        let mut smoothed = plane.clone();
        for pass in 1..=pass_total {
            // Decreasing step sizes whose sum matches the global solution.
            let scale = 3f32.sqrt() * 2f32.powi((pass_total - pass) as i32)
                / (4f32.powi(pass_total as i32) - 1.0).sqrt();
            let scaled_lambda = lambda * scale;
            smoothed = Self::solve_rows(&smoothed, &horizontal_weights, scaled_lambda);
            smoothed = Self::transpose(&Self::solve_rows(
                &Self::transpose(&smoothed),
                &vertical_weights,
                scaled_lambda,
            ));
        }
        smoothed
    }

    fn regularise(
        &self,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_pixels: f32,
    ) -> Plane {
        DepthPlane::apply_normalised(self, depth, confidence, guide, radius_pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The width of the test planes.
    const WIDTH: usize = 64;
    /// The height of the test planes.
    const HEIGHT: usize = 48;

    /// Builders of the planes the smoother tests start from.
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
    fn fgs_preserves_constant_input() {
        let depth = Planes::plane(|_, _| 3.0);
        let confidence = Planes::plane(|_, _| 1.0);
        // A textured guide: weights vary but a constant stays constant.
        let guide = Planes::plane(|x, y| ((x * 7 + y * 13) % 17) as f32 / 17.0);
        for radius in [1.0f32, 8.0, 32.0] {
            let out = FgsRegulariser::default().regularise(&depth, &confidence, &guide, radius);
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
    fn fgs_fills_zero_confidence_hole_from_surroundings() {
        let hole = |x: usize, y: usize| (20..44).contains(&x) && (14..34).contains(&y);
        let depth = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 5.0 });
        let confidence = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 1.0 });
        let guide = Planes::plane(|_, _| 0.5);
        let out = FgsRegulariser::default().regularise(&depth, &confidence, &guide, 4.0);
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
    fn fgs_keeps_step_at_guide_edge_and_smooths_inside() {
        let edge = WIDTH / 2;
        let noise = |x: usize, y: usize| {
            let hash = ((x * 73_856_093) ^ (y * 19_349_663)).wrapping_mul(2_654_435_761) >> 16;
            (hash % 1000) as f32 / 1000.0 - 0.5
        };
        let depth = Planes::plane(|x, y| if x < edge { 0.0 } else { 10.0 } + noise(x, y));
        let confidence = Planes::plane(|_, _| 1.0);
        let guide = Planes::plane(|x, _| if x < edge { 0.2 } else { 0.8 });
        let out = FgsRegulariser::default().regularise(&depth, &confidence, &guide, 6.0);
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
