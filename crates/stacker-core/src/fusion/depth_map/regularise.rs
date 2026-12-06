//! Between the passes: from accumulators to a clean depth map, and the trait
//! the edge-aware regularisers implement.

use super::accumulator::DepthAccumulator;
use crate::image::Plane;
use rayon::prelude::*;

/// Smooths a depth map with the help of a guide image. All planes have the
/// size of the depth map; `radius_pixels` is in the pixels of those planes.
pub trait DepthRegulariser: Send + Sync {
    /// A linear, guide-aware smoothing of `plane`.
    fn smooth(&self, plane: &Plane, guide: &Plane, radius_pixels: f32) -> Plane;

    /// The depth after smoothing where `confidence` (0..=1) says the estimate
    /// is trustworthy; zero-confidence holes are filled from their surroundings.
    fn regularise(
        &self,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_pixels: f32,
    ) -> Plane;
}

/// Below this smoothed confidence a block has no usable neighbourhood and is
/// filled by `pull_push_fill` instead.
const MINIMUM_SUPPORT: f32 = 1e-3;

/// The steps that turn the accumulators into a clean depth plane.
pub struct DepthPlane;

impl DepthPlane {
    /// `R(C * d) / R(C)` with `R` the regulariser's smoother; blocks that `R(C)`
    /// does not reach take the pull-push fill.
    pub fn apply_normalised(
        regulariser: &dyn DepthRegulariser,
        depth: &Plane,
        confidence: &Plane,
        guide: &Plane,
        radius_pixels: f32,
    ) -> Plane {
        let weighted = Plane {
            width: depth.width,
            height: depth.height,
            data: depth
                .data
                .iter()
                .zip(&confidence.data)
                .map(|(denominator_value, confident)| denominator_value * confident)
                .collect(),
        };
        let numerator = regulariser.smooth(&weighted, guide, radius_pixels);
        let denominator = regulariser.smooth(confidence, guide, radius_pixels);
        let mut out = numerator;
        let unsupported = denominator
            .data
            .iter()
            .any(|&denominator_value| denominator_value < MINIMUM_SUPPORT);
        let filled = unsupported.then(|| Self::pull_push_fill(depth, confidence));
        for (index, (output_value, denominator_value)) in
            out.data.iter_mut().zip(&denominator.data).enumerate()
        {
            *output_value = match &filled {
                Some(filled_plane) if *denominator_value < MINIMUM_SUPPORT => {
                    filled_plane.data[index]
                }
                _ => *output_value / denominator_value,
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
                    .map(|(depth_value, confident)| depth_value * confident)
                    .collect(),
            },
            confidence.clone(),
        )];
        loop {
            let (weighted_depth, weight) = &levels[levels.len() - 1];
            if weighted_depth.width <= 1 && weighted_depth.height <= 1 {
                break;
            }
            let halved = (Self::sum_halve(weighted_depth), Self::sum_halve(weight));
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
    fn blend_level((weighted_depth, weights): &(Plane, Plane), coarser: Option<&Plane>) -> Plane {
        let up = coarser.map(|coarse| {
            Self::upsample_bilinear(coarse, weighted_depth.width, weighted_depth.height)
        });
        let data = (0..weighted_depth.data.len())
            .map(|index| {
                let clamped = weights.data[index].clamp(0.0, 1.0);
                let own = if weights.data[index] > 0.0 {
                    weighted_depth.data[index] / weights.data[index]
                } else {
                    0.0
                };
                match &up {
                    Some(upsampled) => clamped * own + (1.0 - clamped) * upsampled.data[index],
                    None => clamped * own,
                }
            })
            .collect();
        Plane {
            width: weighted_depth.width,
            height: weighted_depth.height,
            data,
        }
    }

    /// The blocks of 2 x 2 samples of `plane`, summed.
    fn sum_halve(plane: &Plane) -> Plane {
        let (width, height) = (plane.width as usize, plane.height as usize);
        let (output_width, output_height) = (width.div_ceil(2), height.div_ceil(2));
        let mut data = vec![0.0f32; output_width * output_height];
        for y in 0..height {
            for x in 0..width {
                data[(y / 2) * output_width + x / 2] += plane.data[y * width + x];
            }
        }
        Plane {
            width: output_width as u32,
            height: output_height as u32,
            data,
        }
    }

    /// Bilinear resize by sample position; used to push a coarse level down.
    pub(crate) fn upsample_bilinear(plane: &Plane, width: u32, height: u32) -> Plane {
        let (source_width, source_height) = (plane.width as usize, plane.height as usize);
        let (scale_x, scale_y) = (
            source_width as f32 / width as f32,
            source_height as f32 / height as f32,
        );
        let mut data = vec![0.0f32; width as usize * height as usize];
        for (y, row) in data.chunks_mut(width as usize).enumerate() {
            let source_y =
                ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (source_height - 1) as f32);
            let (y0, fraction_y) = (source_y.floor() as usize, source_y.fract());
            let y1 = (y0 + 1).min(source_height - 1);
            for (x, output_value) in row.iter_mut().enumerate() {
                let source_x =
                    ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (source_width - 1) as f32);
                let (x0, fraction_x) = (source_x.floor() as usize, source_x.fract());
                let x1 = (x0 + 1).min(source_width - 1);
                let top = plane.data[y0 * source_width + x0] * (1.0 - fraction_x)
                    + plane.data[y0 * source_width + x1] * fraction_x;
                let bottom = plane.data[y1 * source_width + x0] * (1.0 - fraction_x)
                    + plane.data[y1 * source_width + x1] * fraction_x;
                *output_value = top * (1.0 - fraction_y) + bottom * fraction_y;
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
    pub fn subframe_index(accumulator: &DepthAccumulator) -> Plane {
        let last = accumulator.frames.saturating_sub(1) as u32;
        let data = (0..accumulator.best.len())
            .map(|index| {
                let frame = accumulator.index[index];
                if frame == 0 || frame == last {
                    return frame as f32;
                }
                let (left, best, right) = (
                    accumulator.left[index],
                    accumulator.best[index],
                    accumulator.right[index],
                );
                let denominator = left - 2.0 * best + right;
                // `best` is the maximum, so `denom <= 0` and the offset stays within +-0.5.
                let offset = if denominator < 0.0 {
                    0.5 * (left - right) / denominator
                } else {
                    0.0
                };
                frame as f32 + offset.clamp(-0.5, 0.5)
            })
            .collect();
        Plane {
            width: accumulator.width,
            height: accumulator.height,
            data,
        }
    }

    /// How far a block's depth can be trusted, 0..=1: the winner must clear `tau`
    /// (the noise threshold) and stand out from the average frame.
    pub fn confidence(accumulator: &DepthAccumulator, tau: f32) -> Plane {
        let frame_count = accumulator.frames as f32;
        let data = (0..accumulator.best.len())
            .map(|index| {
                let best = accumulator.best[index];
                if best <= 0.0 {
                    return 0.0;
                }
                let strength = ((best - tau) / best).clamp(0.0, 1.0);
                let contrast =
                    (best / (accumulator.sum[index] / frame_count) / 3.0).clamp(0.0, 1.0);
                strength * contrast
            })
            .collect();
        Plane {
            width: accumulator.width,
            height: accumulator.height,
            data,
        }
    }

    /// 5 x 5 median of `depth` weighted by `confidence`; blocks without any
    /// confident neighbour keep their value.
    pub fn weighted_median_5x5(depth: &Plane, confidence: &Plane) -> Plane {
        let (width, height) = (depth.width as usize, depth.height as usize);
        let mut data = vec![0.0f32; width * height];
        if width > 0 {
            data.par_chunks_mut(width).enumerate().for_each(|(y, out)| {
                let mut window: Vec<(f32, f32)> = Vec::with_capacity(25);
                for (x, output_value) in out.iter_mut().enumerate() {
                    window.clear();
                    for window_y in y.saturating_sub(2)..(y + 3).min(height) {
                        for window_x in x.saturating_sub(2)..(x + 3).min(width) {
                            let confidence_value = confidence.data[window_y * width + window_x];
                            if confidence_value > 0.0 {
                                window.push((
                                    depth.data[window_y * width + window_x],
                                    confidence_value,
                                ));
                            }
                        }
                    }
                    let total: f32 = window.iter().map(|entry| entry.1).sum();
                    *output_value = if window.is_empty() {
                        depth.data[y * width + x]
                    } else {
                        window.sort_by(|first, second| first.0.total_cmp(&second.0));
                        let mut accumulated = 0.0;
                        window
                            .iter()
                            .find(|entry| {
                                accumulated += entry.1;
                                accumulated >= 0.5 * total
                            })
                            .map_or(window[window.len() - 1].0, |entry| entry.0)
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
            let mut accumulator = DepthAccumulator::new(1, 1, values_per_frame.len());
            for (frame, value) in values_per_frame.iter().enumerate() {
                accumulator.update(frame, 0, 1, &[*value], &[0.0]);
            }
            accumulator
        }
    }

    /// The sub-frame index is the vertex of the parabola through the best frame and its neighbours.
    #[test]
    fn subframe_index_interpolates_parabola() {
        // f(k) = 10 - (k - v)^2 sampled at five frames: the index is the vertex v.
        for vertex in [1.6f32, 2.0, 2.3, 2.45, 2.5] {
            let samples: Vec<f32> = (0..5)
                .map(|frame| 10.0 - (frame as f32 - vertex).powi(2))
                .collect();
            let interpolated =
                DepthPlane::subframe_index(&Accumulators::from_values(&samples)).data[0];
            assert!(
                (interpolated - vertex).abs() < 1e-5,
                "vertex {v}: got {d}",
                d = interpolated,
                v = vertex
            );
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

    /// The weighted median removes an isolated speckle.
    #[test]
    fn weighted_median_removes_isolated_speckle() {
        let (width, height) = (15usize, 15usize);
        let mut depth = Plane::new(15, 15, vec![5.0; width * height]).unwrap();
        let confidence = Plane::new(15, 15, vec![1.0; width * height]).unwrap();
        depth.data[7 * width + 7] = 40.0;
        depth.data[3 * width + 12] = -20.0;
        let out = DepthPlane::weighted_median_5x5(&depth, &confidence);
        assert!(out.data.iter().all(|&value| value == 5.0));
        // A step edge stays where it is.
        let step = Plane::new(
            15,
            15,
            (0..width * height)
                .map(|index| if index % width < 7 { 1.0 } else { 9.0 })
                .collect(),
        )
        .unwrap();
        assert_eq!(DepthPlane::weighted_median_5x5(&step, &confidence), step);
        // Zero-confidence neighbours do not vote: the lone confident block wins.
        let mut sparse_confidence = Plane::new(15, 15, vec![0.0; width * height]).unwrap();
        sparse_confidence.data[7 * width + 7] = 0.2;
        let out = DepthPlane::weighted_median_5x5(&depth, &sparse_confidence);
        assert_eq!(out.data[7 * width + 8], 40.0);
        assert_eq!(out.data[7 * width + 12], depth.data[7 * width + 12]);
    }

    /// The confidence of a block with a flat focus measure is zero.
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

    /// The normalised smoothing keeps confident values and fills holes from a fallback.
    #[test]
    fn apply_normalised_fills_holes_and_keeps_confident_values() {
        // An identity smoother: confident blocks stay, the hole is filled by the fallback.
        struct Identity;
        impl DepthRegulariser for Identity {
            fn smooth(&self, plane: &Plane, _: &Plane, _: f32) -> Plane {
                plane.clone()
            }
            fn regularise(
                &self,
                depth: &Plane,
                confidence: &Plane,
                guide: &Plane,
                radius: f32,
            ) -> Plane {
                DepthPlane::apply_normalised(self, depth, confidence, guide, radius)
            }
        }
        let (width, height) = (12usize, 12usize);
        let mut depth = Plane::new(12, 12, vec![4.0; width * height]).unwrap();
        let mut confidence_plane = Plane::new(12, 12, vec![1.0; width * height]).unwrap();
        for y in 4..8 {
            for x in 4..8 {
                depth.data[y * width + x] = 99.0;
                confidence_plane.data[y * width + x] = 0.0;
            }
        }
        let guide = Plane::new(12, 12, vec![0.0; width * height]).unwrap();
        let out = Identity.regularise(&depth, &confidence_plane, &guide, 3.0);
        for y in 0..height {
            for x in 0..width {
                assert!((out.data[y * width + x] - 4.0).abs() < 1e-4, "({x},{y})");
            }
        }
    }
}
