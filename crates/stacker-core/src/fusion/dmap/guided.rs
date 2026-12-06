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
    /// The plane of `f(x, y)` over the samples of `a` and `b`.
    fn zip_map(a: &Plane, b: &Plane, f: impl Fn(f32, f32) -> f32) -> Plane {
        Plane {
            width: a.width,
            height: a.height,
            data: a.data.iter().zip(&b.data).map(|(&x, &y)| f(x, y)).collect(),
        }
    }

    /// The mean of the samples of `p`, accumulated in `f64`.
    fn mean_of(p: &Plane) -> f32 {
        (p.data.iter().map(|&v| v as f64).sum::<f64>() / p.data.len().max(1) as f64) as f32
    }
}

impl DepthRegulariser for GuidedRegulariser {
    fn smooth(&self, plane: &Plane, guide: &Plane, radius_px: f32) -> Plane {
        let r = radius_px.round().max(1.0) as u32;
        // The filter commutes with adding a constant; centring keeps
        // float error out of the covariance of near-constant inputs.
        let (mg, mp) = (Self::mean_of(guide), Self::mean_of(plane));
        let g = Plane {
            data: guide.data.iter().map(|v| v - mg).collect(),
            ..guide.clone()
        };
        let p = Plane {
            data: plane.data.iter().map(|v| v - mp).collect(),
            ..plane.clone()
        };
        let ones = Plane {
            width: g.width,
            height: g.height,
            data: vec![1.0; g.data.len()],
        };
        let count = ones.box_sum(r);
        let mean = |x: &Plane| Self::zip_map(&x.box_sum(r), &count, |s, n| s / n);
        let (mean_g, mean_p) = (mean(&g), mean(&p));
        let mean_gp = mean(&Self::zip_map(&g, &p, |a, b| a * b));
        let mean_gg = mean(&Self::zip_map(&g, &g, |a, b| a * b));
        let a = Plane {
            width: g.width,
            height: g.height,
            data: (0..g.data.len())
                .map(|i| {
                    let cov = mean_gp.data[i] - mean_g.data[i] * mean_p.data[i];
                    let var = mean_gg.data[i] - mean_g.data[i] * mean_g.data[i];
                    cov / (var.max(0.0) + self.epsilon)
                })
                .collect(),
        };
        let b = Self::zip_map(
            &mean_p,
            &Self::zip_map(&a, &mean_g, |a, m| a * m),
            |p, am| p - am,
        );
        let (mean_a, mean_b) = (mean(&a), mean(&b));
        Plane {
            width: g.width,
            height: g.height,
            data: (0..g.data.len())
                .map(|i| mean_a.data[i] * g.data[i] + mean_b.data[i] + mp)
                .collect(),
        }
    }

    fn regularise(
        &self,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_px: f32,
    ) -> Plane {
        self.smooth(
            &DepthPlane::pull_push_fill(depth, confidence),
            guide,
            radius_px,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 64;
    const H: usize = 48;

    /// Builders of the planes the filter tests start from.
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
    fn guided_preserves_constant_input() {
        let depth = Planes::plane(|_, _| 3.0);
        let conf = Planes::plane(|_, _| 1.0);
        // A textured guide: weights vary but a constant stays constant.
        let guide = Planes::plane(|x, y| ((x * 7 + y * 13) % 17) as f32 / 17.0);
        for radius in [1.0f32, 8.0, 32.0] {
            let out = GuidedRegulariser::default().regularise(&depth, &conf, &guide, radius);
            let worst = out.data.iter().map(|v| (v - 3.0).abs()).fold(0.0, f32::max);
            assert!(worst < 1e-4, "radius {radius}: {worst}");
        }
    }

    #[test]
    fn guided_fills_zero_confidence_hole_from_surroundings() {
        let hole = |x: usize, y: usize| (20..44).contains(&x) && (14..34).contains(&y);
        let depth = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 5.0 });
        let conf = Planes::plane(|x, y| if hole(x, y) { 0.0 } else { 1.0 });
        let guide = Planes::plane(|_, _| 0.5);
        let out = GuidedRegulariser::default().regularise(&depth, &conf, &guide, 4.0);
        for (i, v) in out.data.iter().enumerate() {
            assert!((v - 5.0).abs() < 0.01, "({}, {}): {v}", i % W, i / W);
        }
    }

    #[test]
    fn guided_keeps_step_at_guide_edge_and_smooths_inside() {
        let edge = W / 2;
        let noise = |x: usize, y: usize| {
            let h = ((x * 73_856_093) ^ (y * 19_349_663)).wrapping_mul(2_654_435_761) >> 16;
            (h % 1000) as f32 / 1000.0 - 0.5
        };
        let depth = Planes::plane(|x, y| if x < edge { 0.0 } else { 10.0 } + noise(x, y));
        let conf = Planes::plane(|_, _| 1.0);
        let guide = Planes::plane(|x, _| if x < edge { 0.2 } else { 0.8 });
        let out = GuidedRegulariser::default().regularise(&depth, &conf, &guide, 6.0);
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
