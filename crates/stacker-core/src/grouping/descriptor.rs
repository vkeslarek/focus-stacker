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
    /// The descriptor of `thumbnail`: luma and the two chroma planes, blurred, reduced to
    /// 32 x 32 and normalised.
    pub fn of(thumbnail: &Rgba8) -> Descriptor {
        let (width, height) = (thumbnail.width, thumbnail.height);
        let count = width as usize * height as usize;
        let mut raw = [
            vec![0.0f32; count],
            vec![0.0f32; count],
            vec![0.0f32; count],
        ];
        for (index, pixel) in thumbnail.data.as_chunks::<4>().0.iter().enumerate() {
            let rgb = [pixel[0], pixel[1], pixel[2]].map(|channel| channel as f32 / 255.0);
            let y = Rgb16::luma(rgb);
            raw[0][index] = y;
            raw[1][index] = rgb[2] - y;
            raw[2][index] = rgb[0] - y;
        }
        let sigma = BLUR_FRACTION * width.max(height) as f32;
        let planes = raw.map(|data| {
            let plane = Plane {
                width,
                height,
                data,
            };
            let small = plane.gaussian_blur(sigma).resize_area(SIDE, SIDE);
            Self::normalise(small.data)
        });
        Descriptor { planes }
    }

    /// `values` shifted to zero mean and scaled to unit variance; all zeros when it has none.
    fn normalise(mut values: Vec<f32>) -> Vec<f32> {
        let count = values.len() as f32;
        let mean = values.iter().sum::<f32>() / count;
        let variance = values.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / count;
        if variance < 1e-10 {
            return vec![0.0; values.len()];
        }
        let inverse_deviation = 1.0 / variance.sqrt();
        values
            .iter_mut()
            .for_each(|x| *x = (*x - mean) * inverse_deviation);
        values
    }

    /// Weighted mean of the zero-normalised cross-correlation of the planes both
    /// descriptors have variance in; -1 to 1, 1 for the same picture up to gain
    /// and offset. 0 when neither has any structure to compare.
    pub fn correlation(&self, other: &Descriptor) -> f32 {
        let (mut sum, mut weight) = (0.0f32, 0.0f32);
        for ((first_plane, second_plane), plane_weight) in
            self.planes.iter().zip(&other.planes).zip(WEIGHTS)
        {
            let (flat_a, flat_second) = (
                first_plane.iter().all(|&value| value == 0.0),
                second_plane.iter().all(|&value| value == 0.0),
            );
            if flat_a || flat_second {
                continue;
            }
            let dot: f32 = first_plane
                .iter()
                .zip(second_plane)
                .map(|(x, y)| x * y)
                .sum();
            sum += plane_weight * dot / first_plane.len() as f32;
            weight += plane_weight;
        }
        if weight == 0.0 { 0.0 } else { sum / weight }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::Scene;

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
            let image = Scene::render(&Scene::new(seed), SIZE, &Transform::identity());
            let count = (SIZE.width * SIZE.height) as usize;
            let mut planes: Vec<Plane> = (0..3)
                .map(|channel| Plane {
                    width: SIZE.width,
                    height: SIZE.height,
                    data: (0..count)
                        .map(|index| image.data[index * 3 + channel] as f32 / 257.0)
                        .collect(),
                })
                .collect();
            if blur > 0.0 {
                planes = planes
                    .iter()
                    .map(|plane| plane.gaussian_blur(blur))
                    .collect();
            }
            let mut data = Vec::with_capacity(count * 4);
            for index in 0..count {
                for plane in &planes {
                    data.push((plane.data[index] * gain).round().clamp(0.0, 255.0) as u8);
                }
                data.push(255);
            }
            Rgba8::new(SIZE.width, SIZE.height, data).unwrap()
        }
    }

    /// A descriptor correlates 1 with itself, and a change of gain keeps the correlation above
    /// 0.995.
    #[test]
    fn zncc_is_one_for_identical_and_gain_invariant() {
        let reference = Descriptor::of(&Thumbnails::of(1, 0.0, 1.0));
        assert!((reference.correlation(&reference) - 1.0).abs() < 1e-4);
        let dimension = Descriptor::of(&Thumbnails::of(1, 0.0, 0.7));
        let correlation = reference.correlation(&dimension);
        assert!(
            correlation > 0.995,
            "gain change gave ZNCC {z}",
            z = correlation
        );
    }

    /// The correlation of the same scene stays above 0.95 at blur sigmas 1.5, 3 and 5.
    #[test]
    fn zncc_is_high_for_same_scene_with_different_blur() {
        let sharp = Descriptor::of(&Thumbnails::of(2, 0.0, 1.0));
        for sigma in [1.5f32, 3.0, 5.0] {
            let blurred = Descriptor::of(&Thumbnails::of(2, sigma, 1.0));
            let correlation = sharp.correlation(&blurred);
            assert!(
                correlation > 0.95,
                "blur {sigma} gave ZNCC {z}",
                z = correlation
            );
        }
    }

    /// The correlation of different scenes stays below 0.5.
    #[test]
    fn zncc_is_low_for_different_scenes() {
        let reference = Descriptor::of(&Thumbnails::of(1, 0.0, 1.0));
        for seed in [2u64, 3, 4, 1000] {
            let correlation =
                reference.correlation(&Descriptor::of(&Thumbnails::of(seed, 0.0, 1.0)));
            assert!(
                correlation < 0.5,
                "seed 1 vs {seed}: ZNCC {z}",
                z = correlation
            );
        }
    }
}
