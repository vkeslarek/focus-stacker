//! A focus-insensitive global descriptor: the thumbnail reduced to 32 x 32
//! luma and two chroma planes after a strong blur, each plane normalised to
//! zero mean and unit variance. Defocus changes it little; a different scene
//! changes it a lot.

use crate::image::{Plane, Rgb16, Rgba8};

/// Side of the reduced planes, in pixels.
const SIDE: u32 = 32;
/// Gaussian sigma as a fraction of the thumbnail's longer side.
const BLUR_FRACTION: f32 = 0.04;
/// Weights of the luma and the two chroma planes in `Descriptor::correlation`.
const WEIGHTS: [f32; 3] = [1.0, 0.5, 0.5];

/// Three normalised 32 x 32 planes: luma, `B - Y`, `R - Y`. A plane with no
/// variance is stored as zeros and left out of `zncc`.
#[derive(Clone, Debug, PartialEq)]
pub struct Descriptor {
    planes: [Vec<f32>; 3],
}

impl Descriptor {
    /// The descriptor of `thumb`: luma and the two chroma planes, blurred, reduced to
    /// 32 x 32 and normalised.
    pub fn of(thumb: &Rgba8) -> Descriptor {
        let (w, h) = (thumb.width, thumb.height);
        let n = w as usize * h as usize;
        let mut raw = [vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]];
        for (i, px) in thumb.data.as_chunks::<4>().0.iter().enumerate() {
            let rgb = [px[0], px[1], px[2]].map(|v| v as f32 / 255.0);
            let y = Rgb16::luma(rgb);
            raw[0][i] = y;
            raw[1][i] = rgb[2] - y;
            raw[2][i] = rgb[0] - y;
        }
        let sigma = BLUR_FRACTION * w.max(h) as f32;
        let planes = raw.map(|data| {
            let plane = Plane {
                width: w,
                height: h,
                data,
            };
            let small = plane.gaussian_blur(sigma).resize_area(SIDE, SIDE);
            Self::normalise(small.data)
        });
        Descriptor { planes }
    }

    /// `v` shifted to zero mean and scaled to unit variance; all zeros when it has none.
    fn normalise(mut v: Vec<f32>) -> Vec<f32> {
        let n = v.len() as f32;
        let mean = v.iter().sum::<f32>() / n;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n;
        if var < 1e-10 {
            return vec![0.0; v.len()];
        }
        let inv = 1.0 / var.sqrt();
        v.iter_mut().for_each(|x| *x = (*x - mean) * inv);
        v
    }

    /// Weighted mean of the zero-normalised cross-correlation of the planes both
    /// descriptors have variance in; -1 to 1, 1 for the same picture up to gain
    /// and offset. 0 when neither has any structure to compare.
    pub fn correlation(&self, other: &Descriptor) -> f32 {
        let (mut sum, mut weight) = (0.0f32, 0.0f32);
        for ((pa, pb), w) in self.planes.iter().zip(&other.planes).zip(WEIGHTS) {
            let (flat_a, flat_b) = (pa.iter().all(|&v| v == 0.0), pb.iter().all(|&v| v == 0.0));
            if flat_a || flat_b {
                continue;
            }
            let dot: f32 = pa.iter().zip(pb).map(|(x, y)| x * y).sum();
            sum += w * dot / pa.len() as f32;
            weight += w;
        }
        if weight == 0.0 { 0.0 } else { sum / weight }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};

    /// Size of the test thumbnails.
    const SIZE: Size = Size {
        width: 192,
        height: 128,
    };

    /// Synthetic thumbnails of the test scenes.
    struct Thumbnails;

    impl Thumbnails {
        /// The thumbnail of scene `seed`, blurred by `blur` and scaled by `gain`.
        fn of(seed: u64, blur: f32, gain: f32) -> Rgba8 {
            let img = render(&Scene::new(seed), SIZE, &Transform::identity());
            let n = (SIZE.width * SIZE.height) as usize;
            let mut planes: Vec<Plane> = (0..3)
                .map(|c| Plane {
                    width: SIZE.width,
                    height: SIZE.height,
                    data: (0..n).map(|i| img.data[i * 3 + c] as f32 / 257.0).collect(),
                })
                .collect();
            if blur > 0.0 {
                planes = planes.iter().map(|p| p.gaussian_blur(blur)).collect();
            }
            let mut data = Vec::with_capacity(n * 4);
            for i in 0..n {
                for p in &planes {
                    data.push((p.data[i] * gain).round().clamp(0.0, 255.0) as u8);
                }
                data.push(255);
            }
            Rgba8::new(SIZE.width, SIZE.height, data).unwrap()
        }
    }

    #[test]
    fn zncc_is_one_for_identical_and_gain_invariant() {
        let a = Descriptor::of(&Thumbnails::of(1, 0.0, 1.0));
        assert!((a.correlation(&a) - 1.0).abs() < 1e-4);
        let dim = Descriptor::of(&Thumbnails::of(1, 0.0, 0.7));
        let z = a.correlation(&dim);
        assert!(z > 0.995, "gain change gave ZNCC {z}");
    }

    #[test]
    fn zncc_is_high_for_same_scene_with_different_blur() {
        let sharp = Descriptor::of(&Thumbnails::of(2, 0.0, 1.0));
        for sigma in [1.5f32, 3.0, 5.0] {
            let blurred = Descriptor::of(&Thumbnails::of(2, sigma, 1.0));
            let z = sharp.correlation(&blurred);
            assert!(z > 0.95, "blur {sigma} gave ZNCC {z}");
        }
    }

    #[test]
    fn zncc_is_low_for_different_scenes() {
        let a = Descriptor::of(&Thumbnails::of(1, 0.0, 1.0));
        for seed in [2u64, 3, 4, 1000] {
            let z = a.correlation(&Descriptor::of(&Thumbnails::of(seed, 0.0, 1.0)));
            assert!(z < 0.5, "seed 1 vs {seed}: ZNCC {z}");
        }
    }
}
