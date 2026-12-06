//! An analytic image: any frame under any transform is evaluated exactly,
//! without interpolation.
//!
//! The scene is an unbounded field built from 64 px cells. Each cell holds two
//! Gaussian blobs and one soft-edged disc at hash-derived positions, so the
//! content has detail at every scale from 1.5 px to about 40 px and is the
//! same whatever image size is rendered. A low-texture_colour texture of three
//! sinusoids (periods 6 to 40 px) adds fine detail for focus measures.

use crate::align::model::{Point, Transform};
use crate::image::{Rgb16, Size};
use rayon::prelude::*;

/// The side of one cell of the scene, in pixels.
const CELL: f64 = 64.0;

/// The analytic image of one seed: the same seed gives the same field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    /// The seed that every cell and the texture derive their values from.
    pub seed: u64,
}

/// A stream of uniform values in [0, 1) from a key.
pub(super) struct RandomStream(u64);

impl RandomStream {
    /// Scrambles `value` into a well-spread 64-bit key (splitmix64).
    fn mix(mut value: u64) -> u64 {
        value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// The stream that starts from `seed`.
    pub(super) fn new(seed: u64) -> Self {
        RandomStream(Self::mix(seed))
    }

    /// The next value of the stream, in [0, 1).
    fn next(&mut self) -> f64 {
        self.0 = Self::mix(self.0);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The next value of the stream, mapped to `[minimum, maximum)`.
    pub(super) fn range(&mut self, minimum: f64, maximum: f64) -> f64 {
        minimum + (maximum - minimum) * self.next()
    }
}

impl Scene {
    /// The scene of `seed`.
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// The stream of the cell `(cell_x, cell_y)`.
    fn cell_stream(&self, cell_x: i64, cell_y: i64) -> RandomStream {
        let key = RandomStream::mix(self.seed ^ 0xA5A5_5A5A_1234_5678)
            ^ RandomStream::mix((cell_x as u64).wrapping_mul(0x1000_0000_01B3))
            ^ RandomStream::mix((cell_y as u64).wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x77);
        RandomStream(RandomStream::mix(key))
    }

    /// Colour in 0..=1 at the continuous position `(x, y)`.
    pub fn sample(&self, x: f64, y: f64) -> [f32; 3] {
        let (first_x, first_y) = ((x / CELL).floor() as i64, (y / CELL).floor() as i64);
        let mut accumulated = [0.0f64; 3];
        for cell_y in first_y - 1..=first_y + 1 {
            for cell_x in first_x - 1..=first_x + 1 {
                let mut stream = self.cell_stream(cell_x, cell_y);
                let (origin_x, origin_y) = (cell_x as f64 * CELL, cell_y as f64 * CELL);
                for kind in 0..3 {
                    let (blob_x, blob_y) = (
                        origin_x + stream.range(0.0, CELL),
                        origin_y + stream.range(0.0, CELL),
                    );
                    let size = (stream.range(1.0f64.ln(), 4.0f64.ln()).exp()) * 5.0;
                    let colour = [
                        stream.range(-1.0, 1.0),
                        stream.range(-1.0, 1.0),
                        stream.range(-1.0, 1.0),
                    ];
                    let offset_square = (x - blob_x).powi(2) + (y - blob_y).powi(2);
                    let weight = if kind < 2 {
                        // Gaussian blob, sigma 5 to 20 px.
                        (-offset_square / (2.0 * size * size)).exp()
                    } else {
                        // Disc of radius 5 to 20 px with a 1.5 px soft edge.
                        let edge = ((size - offset_square.sqrt()) / 3.0 + 0.5).clamp(0.0, 1.0);
                        edge * edge * (3.0 - 2.0 * edge)
                    };
                    for (sum, component) in accumulated.iter_mut().zip(colour) {
                        *sum += component * weight;
                    }
                }
            }
        }
        let mut texture_stream = RandomStream(RandomStream::mix(self.seed ^ 0x7E57_7E57));
        let mut texture = [0.0f64; 3];
        for _ in 0..3 {
            let (period, angle, phase) = (
                texture_stream.range(6.0, 40.0),
                texture_stream.range(0.0, std::f64::consts::PI),
                texture_stream.range(0.0, std::f64::consts::TAU),
            );
            let texture_colour = [
                texture_stream.range(-1.0, 1.0),
                texture_stream.range(-1.0, 1.0),
                texture_stream.range(-1.0, 1.0),
            ];
            let argument =
                std::f64::consts::TAU * (x * angle.cos() + y * angle.sin()) / period + phase;
            let signal = argument.sin();
            for (value, weight) in texture.iter_mut().zip(texture_colour) {
                *value += 0.04 * weight * signal;
            }
        }
        let mut out = [0.0f32; 3];
        for channel in 0..3 {
            out[channel] = (0.5 + 0.5 * (0.9 * accumulated[channel]).tanh() + texture[channel])
                .clamp(0.0, 1.0) as f32;
        }
        out
    }

    /// Renders the scene as a frame of `size` pixels in which the scene point `p`
    /// appears at `transform.apply(p)` (`transform` maps scene, i.e. reference,
    /// coordinates to frame coordinates). Pixel `(column, row)` samples the scene at
    /// its centre.
    pub fn render(&self, size: Size, transform: &Transform) -> Rgb16 {
        let inverse = transform.inverse();
        let width = size.width as usize;
        let mut data = vec![0u16; width * size.height as usize * 3];
        if width > 0 {
            data.par_chunks_mut(width * 3)
                .enumerate()
                .for_each(|(row, samples)| {
                    for (column, pixel) in samples.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                        let point =
                            inverse.apply(Point::new(column as f64 + 0.5, row as f64 + 0.5));
                        let colour = self.sample(point.x, point.y);
                        *pixel = colour.map(Rgb16::code_from_unit);
                    }
                });
        }
        Rgb16 {
            width: size.width,
            height: size.height,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The checks that the scene tests share.
    struct SceneChecks;

    impl SceneChecks {
        /// The side of the frames of these tests, in pixels.
        const SIZE: Size = Size {
            width: 256,
            height: 256,
        };

        /// The zero-normalised correlation of two images of equal size.
        fn correlation(first: &Rgb16, second: &Rgb16) -> f64 {
            let count = first.data.len() as f64;
            let mean =
                |samples: &[u16]| samples.iter().map(|&sample| sample as f64).sum::<f64>() / count;
            let (first_mean, second_mean) = (mean(&first.data), mean(&second.data));
            let (mut cross, mut first_energy, mut second_energy) = (0.0, 0.0, 0.0);
            for (&x, &y) in first.data.iter().zip(&second.data) {
                let (x, y) = (x as f64 - first_mean, y as f64 - second_mean);
                cross += x * y;
                first_energy += x * x;
                second_energy += y * y;
            }
            cross / (first_energy * second_energy).sqrt()
        }
    }

    /// The same scene and transform give the same image, and the image has real content.
    #[test]
    fn scene_render_is_deterministic() {
        let transform = Transform::similarity(1.02, 0.01, 3.0, -2.0);
        let first = Scene::new(5).render(SceneChecks::SIZE, &transform);
        let second = Scene::new(5).render(SceneChecks::SIZE, &transform);
        assert_eq!(first, second);
        assert_eq!(
            Scene::new(5).sample(10.25, 33.5),
            Scene::new(5).sample(10.25, 33.5)
        );
        // The image has real content: not flat, and uses a wide range of values.
        let (minimum, maximum) = first
            .data
            .iter()
            .fold((u16::MAX, 0), |(low, high), &sample| {
                (low.min(sample), high.max(sample))
            });
        assert!(
            maximum - minimum > 30_000,
            "range {lo}..{hi}",
            lo = minimum,
            hi = maximum
        );
    }

    /// A shift moves the content exactly: each pixel equals the shifted sample.
    #[test]
    fn scene_render_under_shift_matches_shifted_sampling() {
        let scene = Scene::new(11);
        let (shift_x, shift_y) = (7.25, -3.5);
        let image = scene.render(SceneChecks::SIZE, &Transform::translation(shift_x, shift_y));
        for (row, column) in [
            (0usize, 0usize),
            (10, 200),
            (128, 128),
            (255, 255),
            (77, 13),
        ] {
            let want = scene
                .sample(column as f64 + 0.5 - shift_x, row as f64 + 0.5 - shift_y)
                .map(Rgb16::code_from_unit);
            let at = (row * 256 + column) * 3;
            assert_eq!(
                image.data[at..at + 3],
                want,
                "pixel ({i}, {j})",
                i = column,
                j = row
            );
        }
        // A whole-image shift by an integer number of pixels moves the content exactly.
        let base = scene.render(SceneChecks::SIZE, &Transform::identity());
        let moved = scene.render(SceneChecks::SIZE, &Transform::translation(5.0, 3.0));
        for row in 3..256usize {
            for column in 5..256usize {
                let (from, to) = (((row - 3) * 256 + column - 5) * 3, (row * 256 + column) * 3);
                assert_eq!(base.data[from..from + 3], moved.data[to..to + 3]);
            }
        }
    }

    /// Scenes of different seeds do not correlate.
    #[test]
    fn different_seeds_are_uncorrelated() {
        let identity = Transform::identity();
        let first = Scene::new(1).render(SceneChecks::SIZE, &identity);
        assert!((SceneChecks::correlation(&first, &first) - 1.0).abs() < 1e-12);
        for other in [2u64, 3, 4, 1000] {
            let second = Scene::new(other).render(SceneChecks::SIZE, &identity);
            let correlation = SceneChecks::correlation(&first, &second);
            assert!(
                correlation.abs() < 0.3,
                "seed 1 vs {other}: ZNCC {z}",
                z = correlation
            );
        }
    }
}
