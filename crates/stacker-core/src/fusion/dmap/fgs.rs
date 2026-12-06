//! The fast global smoother of Min et al. 2014: a weighted-least-squares
//! smoothing solved as alternating one-dimensional tridiagonal systems.

use super::regularise::{DepthPlane, DepthRegulariser};
use crate::image::Plane;
use rayon::prelude::*;

/// The fast global smoother, with its two parameters.
#[derive(Clone, Copy, Debug)]
pub struct FgsRegulariser {
    /// Guide difference that cuts the smoothing weight to 1/e.
    pub sigma_c: f32,
    /// Horizontal-plus-vertical rounds.
    pub iterations: u32,
}

impl Default for FgsRegulariser {
    fn default() -> Self {
        Self {
            sigma_c: 0.05,
            iterations: 3,
        }
    }
}

impl FgsRegulariser {
    /// The transpose of `p`.
    fn transpose(p: &Plane) -> Plane {
        let (w, h) = (p.width as usize, p.height as usize);
        let mut data = vec![0.0; w * h];
        if h > 0 {
            data.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
                for (y, v) in col.iter_mut().enumerate() {
                    *v = p.data[y * w + x];
                }
            });
        }
        Plane {
            width: p.height,
            height: p.width,
            data,
        }
    }

    /// Weights between each pixel and its right neighbour (`width - 1` per row).
    fn edge_weights(&self, guide: &Plane) -> Vec<f32> {
        let w = guide.width as usize;
        if w < 2 {
            return Vec::new();
        }
        guide
            .data
            .par_chunks(w)
            .flat_map_iter(|row| {
                row.windows(2)
                    .map(|p| (-(p[1] - p[0]).abs() / self.sigma_c).exp())
            })
            .collect()
    }

    /// Solves `(I + lambda * L) u = f` along every row, `L` the weighted path
    /// Laplacian of the row (Thomas algorithm).
    fn solve_rows(f: &Plane, weights: &[f32], lambda: f32) -> Plane {
        let w = f.width as usize;
        let mut out = f.clone();
        if w < 2 {
            return out;
        }
        out.data
            .par_chunks_mut(w)
            .zip(weights.par_chunks(w - 1))
            .for_each(|(row, wt)| {
                // Forward elimination: row i has lower -lambda*wt[i-1], upper -lambda*wt[i].
                let mut c_prime = vec![0.0f32; w];
                let mut d_prime = vec![0.0f32; w];
                for i in 0..w {
                    let lo = if i > 0 { lambda * wt[i - 1] } else { 0.0 };
                    let hi = if i + 1 < w { lambda * wt[i] } else { 0.0 };
                    let b = 1.0 + lo + hi;
                    let (cp, dp) = if i == 0 {
                        (0.0, 0.0)
                    } else {
                        (c_prime[i - 1], d_prime[i - 1])
                    };
                    let denom = b + lo * cp;
                    c_prime[i] = -hi / denom;
                    d_prime[i] = (row[i] + lo * dp) / denom;
                }
                row[w - 1] = d_prime[w - 1];
                for i in (0..w - 1).rev() {
                    row[i] = d_prime[i] - c_prime[i] * row[i + 1];
                }
            });
        out
    }
}

impl DepthRegulariser for FgsRegulariser {
    fn smooth(&self, plane: &Plane, guide: &Plane, radius_px: f32) -> Plane {
        let t_total = self.iterations.max(1);
        let lambda = radius_px.max(0.0).powi(2);
        let wh = self.edge_weights(guide);
        let gt = Self::transpose(guide);
        let wv = self.edge_weights(&gt);
        let mut u = plane.clone();
        for t in 1..=t_total {
            // Decreasing step sizes whose sum matches the global solution.
            let scale = 3f32.sqrt() * 2f32.powi((t_total - t) as i32)
                / (4f32.powi(t_total as i32) - 1.0).sqrt();
            let l = lambda * scale;
            u = Self::solve_rows(&u, &wh, l);
            u = Self::transpose(&Self::solve_rows(&Self::transpose(&u), &wv, l));
        }
        u
    }

    fn regularise(
        &self,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_px: f32,
    ) -> Plane {
        DepthPlane::apply_normalised(self, depth, confidence, guide, radius_px)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 48;

    /// Builders of the planes the smoother tests start from.
    struct Planes;

    impl Planes {
        /// A `W` by `H` plane whose value at `(x, y)` is `f(x, y)`.
        fn plane(f: impl Fn(usize, usize) -> f32) -> Plane {
            Plane::new(
                W as u32,
                H as u32,
                (0..W * H).map(|i| f(i % W, i / W)).collect(),
            )
            .unwrap()
        }
    }

    #[test]
    fn fgs_preserves_constant_input() {
        let depth = Planes::plane(|_, _| 3.0);
        let conf = Planes::plane(|_, _| 1.0);
        // A textured guide: weights vary but a constant stays constant.
        let guide = Planes::plane(|x, y| ((x * 7 + y * 13) % 17) as f32 / 17.0);
        for radius in [1.0f32, 8.0, 32.0] {
            let out = FgsRegulariser::default().regularise(&depth, &conf, &guide, radius);
            let worst = out.data.iter().map(|v| (v - 3.0).abs()).fold(0.0, f32::max);
            assert!(worst < 1e-4, "radius {radius}: {worst}");
        }
    }

    #[test]
    fn fgs_fills_zero_confidence_hole_from_surroundings() {
        let hole = |x: usize, y: usize| (20..44).contains(&x) && (14..34).contains(&y);
        let depth = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 5.0 });
        let conf = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 1.0 });
        let guide = Planes::plane(|_, _| 0.5);
        let out = FgsRegulariser::default().regularise(&depth, &conf, &guide, 4.0);
        for (i, v) in out.data.iter().enumerate() {
            assert!((v - 5.0).abs() < 0.01, "({}, {}): {v}", i % W, i / W);
        }
    }

    #[test]
    fn fgs_keeps_step_at_guide_edge_and_smooths_inside() {
        let edge = W / 2;
        let noise = |x: usize, y: usize| {
            let h = ((x * 73_856_093) ^ (y * 19_349_663)).wrapping_mul(2_654_435_761) >> 16;
            (h % 1000) as f32 / 1000.0 - 0.5
        };
        let depth = Planes::plane(|x, y| if x < edge { 0.0 } else { 10.0 } + noise(x, y));
        let conf = Planes::plane(|_, _| 1.0);
        let guide = Planes::plane(|x, _| if x < edge { 0.2 } else { 0.8 });
        let out = FgsRegulariser::default().regularise(&depth, &conf, &guide, 6.0);
        // The step across the guide edge keeps at least 80% of its height.
        let mean_cols = |p: &Plane, xs: std::ops::Range<usize>| {
            let mut s = 0.0;
            let mut n = 0.0;
            for y in 8..H - 8 {
                for x in xs.clone() {
                    s += p.data[y * W + x] as f64;
                    n += 1.0;
                }
            }
            s / n
        };
        let step = mean_cols(&out, edge..edge + 2) - mean_cols(&out, edge - 2..edge);
        assert!(step >= 8.0, "step {step}");
        // The noise variance inside each side falls at least fivefold.
        let variance = |p: &Plane, xs: std::ops::Range<usize>| {
            let m = mean_cols(p, xs.clone());
            let mut s = 0.0;
            let mut n = 0.0;
            for y in 8..H - 8 {
                for x in xs.clone() {
                    s += (p.data[y * W + x] as f64 - m).powi(2);
                    n += 1.0;
                }
            }
            s / n
        };
        for side in [8..edge - 8, edge + 8..W - 8] {
            let (before, after) = (variance(&depth, side.clone()), variance(&out, side));
            assert!(after * 5.0 <= before, "variance {before} -> {after}");
        }
    }
}
