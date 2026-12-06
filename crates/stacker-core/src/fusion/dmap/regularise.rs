//! Between the passes: from accumulators to a clean depth map, and the trait
//! the edge-aware regularisers implement.

use super::accum::DepthAccumulator;
use crate::image::Plane;
use rayon::prelude::*;

/// Smooths a depth map with the help of a guide image. All planes have the
/// size of the depth map; `radius_px` is in the pixels of those planes.
pub trait DepthRegulariser: Send + Sync {
    /// A linear, guide-aware smoothing of `plane`.
    fn smooth(&self, plane: &Plane, guide: &Plane, radius_px: f32) -> Plane;

    /// The depth after smoothing where `confidence` (0..=1) says the estimate
    /// is trustworthy; zero-confidence holes are filled from their surroundings.
    fn regularise(&self, depth: &Plane, confidence: &Plane, guide: &Plane, radius_px: f32)
    -> Plane;
}

/// Below this smoothed confidence a block has no usable neighbourhood and is
/// filled by `pull_push_fill` instead.
const MIN_SUPPORT: f32 = 1e-3;

/// The steps that turn the accumulators into a clean depth plane.
pub struct DepthPlane;

impl DepthPlane {
    /// `R(C * d) / R(C)` with `R` the regulariser's smoother; blocks that `R(C)`
    /// does not reach take the pull-push fill.
    pub fn apply_normalised(
        reg: &dyn DepthRegulariser,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_px: f32,
    ) -> Plane {
        let weighted = Plane {
            width: depth.width,
            height: depth.height,
            data: depth
                .data
                .iter()
                .zip(&confidence.data)
                .map(|(d, c)| d * c)
                .collect(),
        };
        let num = reg.smooth(&weighted, guide, radius_px);
        let den = reg.smooth(confidence, guide, radius_px);
        let mut out = num;
        let unsupported = den.data.iter().any(|&d| d < MIN_SUPPORT);
        let filled = unsupported.then(|| Self::pull_push_fill(depth, confidence));
        for (i, (o, d)) in out.data.iter_mut().zip(&den.data).enumerate() {
            *o = match &filled {
                Some(f) if *d < MIN_SUPPORT => f.data[i],
                _ => *o / d,
            };
        }
        out
    }

    /// Fills low-confidence blocks from coarser levels of the confidence-weighted
    /// depth: the confident blocks keep their value, the others take a bilinear
    /// upsampling of the average around them. An image with no confidence at all
    /// yields zeros.
    pub fn pull_push_fill(depth: &Plane, confidence: &Plane) -> Plane {
        // Pull: (sum of c * d, sum of c) halved until one block is left.
        let mut levels: Vec<(Plane, Plane)> = vec![(
            Plane {
                width: depth.width,
                height: depth.height,
                data: depth
                    .data
                    .iter()
                    .zip(&confidence.data)
                    .map(|(d, c)| d * c)
                    .collect(),
            },
            confidence.clone(),
        )];
        loop {
            let (wd, w) = &levels[levels.len() - 1];
            if wd.width <= 1 && wd.height <= 1 {
                break;
            }
            let halved = (Self::sum_halve(wd), Self::sum_halve(w));
            levels.push(halved);
        }
        // Push: blend each level's own average with the upsampled coarser result,
        // from the coarsest level (the last) down to the finest.
        let mut result = Self::blend_level(&levels[levels.len() - 1], None);
        for level in levels.iter().rev().skip(1) {
            result = Self::blend_level(level, Some(&result));
        }
        result
    }

    /// One level of the push: the level's own average, blended with `coarser`
    /// (the result of the next coarser level) upsampled to this level's size.
    fn blend_level((wd, w): &(Plane, Plane), coarser: Option<&Plane>) -> Plane {
        let up = coarser.map(|r| Self::upsample_bilinear(r, wd.width, wd.height));
        let data = (0..wd.data.len())
            .map(|i| {
                let c = w.data[i].clamp(0.0, 1.0);
                let own = if w.data[i] > 0.0 {
                    wd.data[i] / w.data[i]
                } else {
                    0.0
                };
                match &up {
                    Some(u) => c * own + (1.0 - c) * u.data[i],
                    None => c * own,
                }
            })
            .collect();
        Plane {
            width: wd.width,
            height: wd.height,
            data,
        }
    }

    /// The blocks of 2 x 2 samples of `p`, summed.
    fn sum_halve(p: &Plane) -> Plane {
        let (w, h) = (p.width as usize, p.height as usize);
        let (ow, oh) = (w.div_ceil(2), h.div_ceil(2));
        let mut data = vec![0.0f32; ow * oh];
        for y in 0..h {
            for x in 0..w {
                data[(y / 2) * ow + x / 2] += p.data[y * w + x];
            }
        }
        Plane {
            width: ow as u32,
            height: oh as u32,
            data,
        }
    }

    /// Bilinear resize by sample position; used to push a coarse level down.
    pub(crate) fn upsample_bilinear(p: &Plane, width: u32, height: u32) -> Plane {
        let (w, h) = (p.width as usize, p.height as usize);
        let (sx, sy) = (w as f32 / width as f32, h as f32 / height as f32);
        let mut data = vec![0.0f32; width as usize * height as usize];
        for (y, row) in data.chunks_mut(width as usize).enumerate() {
            let fy = ((y as f32 + 0.5) * sy - 0.5).clamp(0.0, (h - 1) as f32);
            let (y0, ty) = (fy.floor() as usize, fy.fract());
            let y1 = (y0 + 1).min(h - 1);
            for (x, o) in row.iter_mut().enumerate() {
                let fx = ((x as f32 + 0.5) * sx - 0.5).clamp(0.0, (w - 1) as f32);
                let (x0, tx) = (fx.floor() as usize, fx.fract());
                let x1 = (x0 + 1).min(w - 1);
                let top = p.data[y0 * w + x0] * (1.0 - tx) + p.data[y0 * w + x1] * tx;
                let bottom = p.data[y1 * w + x0] * (1.0 - tx) + p.data[y1 * w + x1] * tx;
                *o = top * (1.0 - ty) + bottom * ty;
            }
        }
        Plane {
            width,
            height,
            data,
        }
    }

    /// The depth of each block as a frame index with a fraction: the vertex of the
    /// parabola through the winner and its two neighbours. A winner at either end
    /// of the stack keeps its integer index.
    pub fn subframe_index(acc: &DepthAccumulator) -> Plane {
        let last = acc.frames.saturating_sub(1) as u32;
        let data = (0..acc.best.len())
            .map(|i| {
                let k = acc.index[i];
                if k == 0 || k == last {
                    return k as f32;
                }
                let (a, b, c) = (acc.left[i], acc.best[i], acc.right[i]);
                let denom = a - 2.0 * b + c;
                // `b` is the maximum, so `denom <= 0` and the offset stays within +-0.5.
                let offset = if denom < 0.0 {
                    0.5 * (a - c) / denom
                } else {
                    0.0
                };
                k as f32 + offset.clamp(-0.5, 0.5)
            })
            .collect();
        Plane {
            width: acc.width,
            height: acc.height,
            data,
        }
    }

    /// How far a block's depth can be trusted, 0..=1: the winner must clear `tau`
    /// (the noise threshold) and stand out from the average frame.
    pub fn confidence(acc: &DepthAccumulator, tau: f32) -> Plane {
        let n = acc.frames as f32;
        let data = (0..acc.best.len())
            .map(|i| {
                let m1 = acc.best[i];
                if m1 <= 0.0 {
                    return 0.0;
                }
                let strength = ((m1 - tau) / m1).clamp(0.0, 1.0);
                let contrast = (m1 / (acc.sum[i] / n) / 3.0).clamp(0.0, 1.0);
                strength * contrast
            })
            .collect();
        Plane {
            width: acc.width,
            height: acc.height,
            data,
        }
    }

    /// 5 x 5 median of `depth` weighted by `confidence`; blocks without any
    /// confident neighbour keep their value.
    pub fn weighted_median_5x5(depth: &Plane, confidence: &Plane) -> Plane {
        let (w, h) = (depth.width as usize, depth.height as usize);
        let mut data = vec![0.0f32; w * h];
        if w > 0 {
            data.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
                let mut window: Vec<(f32, f32)> = Vec::with_capacity(25);
                for (x, o) in out.iter_mut().enumerate() {
                    window.clear();
                    for yy in y.saturating_sub(2)..(y + 3).min(h) {
                        for xx in x.saturating_sub(2)..(x + 3).min(w) {
                            let c = confidence.data[yy * w + xx];
                            if c > 0.0 {
                                window.push((depth.data[yy * w + xx], c));
                            }
                        }
                    }
                    let total: f32 = window.iter().map(|p| p.1).sum();
                    *o = if window.is_empty() {
                        depth.data[y * w + x]
                    } else {
                        window.sort_by(|a, b| a.0.total_cmp(&b.0));
                        let mut acc = 0.0;
                        window
                            .iter()
                            .find(|p| {
                                acc += p.1;
                                acc >= 0.5 * total
                            })
                            .map_or(window[window.len() - 1].0, |p| p.0)
                    };
                }
            });
        }
        Plane {
            width: depth.width,
            height: depth.height,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builders of the accumulators the depth tests read.
    struct Accumulators;

    impl Accumulators {
        /// A one-block accumulator that saw `values_per_frame`, one frame each.
        fn from_values(values_per_frame: &[f32]) -> DepthAccumulator {
            let mut acc = DepthAccumulator::new(1, 1, values_per_frame.len());
            for (k, v) in values_per_frame.iter().enumerate() {
                acc.update(k, 0, 1, &[*v], &[0.0]);
            }
            acc
        }
    }

    #[test]
    fn subframe_index_interpolates_parabola() {
        // f(k) = 10 - (k - v)^2 sampled at five frames: the index is the vertex v.
        for v in [1.6f32, 2.0, 2.3, 2.45, 2.5] {
            let samples: Vec<f32> = (0..5).map(|k| 10.0 - (k as f32 - v).powi(2)).collect();
            let d = DepthPlane::subframe_index(&Accumulators::from_values(&samples)).data[0];
            assert!((d - v).abs() < 1e-5, "vertex {v}: got {d}");
        }
        // Winners at the ends of the stack keep their integer index.
        assert_eq!(
            DepthPlane::subframe_index(&Accumulators::from_values(&[9.0, 4.0, 1.0])).data[0],
            0.0
        );
        assert_eq!(
            DepthPlane::subframe_index(&Accumulators::from_values(&[1.0, 4.0, 9.0])).data[0],
            2.0
        );
        // A two-frame plateau puts the vertex halfway between the frames.
        assert_eq!(
            DepthPlane::subframe_index(&Accumulators::from_values(&[1.0, 5.0, 5.0, 1.0])).data[0],
            1.5
        );
    }

    #[test]
    fn weighted_median_removes_isolated_speckle() {
        let (w, h) = (15usize, 15usize);
        let mut depth = Plane::new(15, 15, vec![5.0; w * h]).unwrap();
        let conf = Plane::new(15, 15, vec![1.0; w * h]).unwrap();
        depth.data[7 * w + 7] = 40.0;
        depth.data[3 * w + 12] = -20.0;
        let out = DepthPlane::weighted_median_5x5(&depth, &conf);
        assert!(out.data.iter().all(|&v| v == 5.0));
        // A step edge stays where it is.
        let step = Plane::new(
            15,
            15,
            (0..w * h)
                .map(|i| if i % w < 7 { 1.0 } else { 9.0 })
                .collect(),
        )
        .unwrap();
        assert_eq!(DepthPlane::weighted_median_5x5(&step, &conf), step);
        // Zero-confidence neighbours do not vote: the lone confident block wins.
        let mut c = Plane::new(15, 15, vec![0.0; w * h]).unwrap();
        c.data[7 * w + 7] = 0.2;
        let out = DepthPlane::weighted_median_5x5(&depth, &c);
        assert_eq!(out.data[7 * w + 8], 40.0);
        assert_eq!(out.data[7 * w + 12], depth.data[7 * w + 12]);
    }

    #[test]
    fn confidence_is_zero_on_flat_regions() {
        let tau = 0.3;
        // No texture: the measure is zero in every frame.
        assert_eq!(
            DepthPlane::confidence(&Accumulators::from_values(&[0.0, 0.0, 0.0, 0.0]), tau).data[0],
            0.0
        );
        // Noise only: a winner below the threshold.
        assert_eq!(
            DepthPlane::confidence(&Accumulators::from_values(&[0.1, 0.25, 0.2, 0.1]), tau).data[0],
            0.0
        );
        // Texture that is equally sharp in every frame says nothing about depth.
        assert!(
            DepthPlane::confidence(&Accumulators::from_values(&[5.0, 5.0, 5.0, 5.0]), tau).data[0]
                < 0.4
        );
        // A clear single peak is trusted.
        assert!(
            DepthPlane::confidence(&Accumulators::from_values(&[0.1, 0.2, 9.0, 0.3]), tau).data[0]
                > 0.9
        );
    }

    #[test]
    fn apply_normalised_fills_holes_and_keeps_confident_values() {
        // An identity smoother: confident blocks stay, the hole is filled by the fallback.
        struct Identity;
        impl DepthRegulariser for Identity {
            fn smooth(&self, plane: &Plane, _: &Plane, _: f32) -> Plane {
                plane.clone()
            }
            fn regularise(&self, d: &Plane, c: &Plane, g: &Plane, r: f32) -> Plane {
                DepthPlane::apply_normalised(self, d, c, g, r)
            }
        }
        let (w, h) = (12usize, 12usize);
        let mut depth = Plane::new(12, 12, vec![4.0; w * h]).unwrap();
        let mut conf = Plane::new(12, 12, vec![1.0; w * h]).unwrap();
        for y in 4..8 {
            for x in 4..8 {
                depth.data[y * w + x] = 99.0;
                conf.data[y * w + x] = 0.0;
            }
        }
        let guide = Plane::new(12, 12, vec![0.0; w * h]).unwrap();
        let out = Identity.regularise(&depth, &conf, &guide, 3.0);
        for y in 0..h {
            for x in 0..w {
                assert!((out.data[y * w + x] - 4.0).abs() < 1e-4, "({x},{y})");
            }
        }
    }
}
