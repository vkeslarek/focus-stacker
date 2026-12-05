//! An analytic image: any frame under any transform is evaluated exactly,
//! without interpolation.
//!
//! The scene is an unbounded field built from 64 px cells. Each cell holds two
//! Gaussian blobs and one soft-edged disc at hash-derived positions, so the
//! content has detail at every scale from 1.5 px to about 40 px and is the
//! same whatever image size is rendered. A low-amplitude texture of three
//! sinusoids (periods 6 to 40 px) adds fine detail for focus measures.

use crate::align::model::{Point, Transform};
use crate::image::{Rgb16, Size};
use rayon::prelude::*;

const CELL: f64 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub seed: u64,
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A stream of uniform values in [0, 1) from a key.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Rng(mix(seed))
    }

    fn next(&mut self) -> f64 {
        self.0 = mix(self.0);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(super) fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

impl Scene {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    fn cell_rng(&self, cx: i64, cy: i64) -> Rng {
        let k = mix(self.seed ^ 0xA5A5_5A5A_1234_5678)
            ^ mix((cx as u64).wrapping_mul(0x1000_0000_01B3))
            ^ mix((cy as u64).wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x77);
        Rng(mix(k))
    }

    /// Colour in 0..=1 at the continuous position `(x, y)`.
    pub fn sample(&self, x: f64, y: f64) -> [f32; 3] {
        let (cx0, cy0) = ((x / CELL).floor() as i64, (y / CELL).floor() as i64);
        let mut acc = [0.0f64; 3];
        for cy in cy0 - 1..=cy0 + 1 {
            for cx in cx0 - 1..=cx0 + 1 {
                let mut rng = self.cell_rng(cx, cy);
                let (ox, oy) = (cx as f64 * CELL, cy as f64 * CELL);
                for kind in 0..3 {
                    let (px, py) = (ox + rng.range(0.0, CELL), oy + rng.range(0.0, CELL));
                    let size = (rng.range(1.0f64.ln(), 4.0f64.ln()).exp()) * 5.0;
                    let colour = [
                        rng.range(-1.0, 1.0),
                        rng.range(-1.0, 1.0),
                        rng.range(-1.0, 1.0),
                    ];
                    let d2 = (x - px).powi(2) + (y - py).powi(2);
                    let weight = if kind < 2 {
                        // Gaussian blob, sigma 5 to 20 px.
                        (-d2 / (2.0 * size * size)).exp()
                    } else {
                        // Disc of radius 5 to 20 px with a 1.5 px soft edge.
                        let t = ((size - d2.sqrt()) / 3.0 + 0.5).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                    for (a, c) in acc.iter_mut().zip(colour) {
                        *a += c * weight;
                    }
                }
            }
        }
        let mut tex = Rng(mix(self.seed ^ 0x7E57_7E57));
        let mut texture = [0.0f64; 3];
        for _ in 0..3 {
            let (period, angle, phase) = (
                tex.range(6.0, 40.0),
                tex.range(0.0, std::f64::consts::PI),
                tex.range(0.0, std::f64::consts::TAU),
            );
            let amp = [
                tex.range(-1.0, 1.0),
                tex.range(-1.0, 1.0),
                tex.range(-1.0, 1.0),
            ];
            let arg = std::f64::consts::TAU * (x * angle.cos() + y * angle.sin()) / period + phase;
            let s = arg.sin();
            for (t, a) in texture.iter_mut().zip(amp) {
                *t += 0.04 * a * s;
            }
        }
        let mut out = [0.0f32; 3];
        for i in 0..3 {
            out[i] = (0.5 + 0.5 * (0.9 * acc[i]).tanh() + texture[i]).clamp(0.0, 1.0) as f32;
        }
        out
    }
}

/// Renders the scene as a frame of `size` pixels in which the scene point `p`
/// appears at `t.apply(p)` (`t` maps scene, i.e. reference, coordinates to
/// frame coordinates). Pixel `(i, j)` samples the scene at its centre.
pub fn render(scene: &Scene, size: Size, t: &Transform) -> Rgb16 {
    let inv = t.inverse();
    let w = size.width as usize;
    let mut data = vec![0u16; w * size.height as usize * 3];
    if w > 0 {
        data.par_chunks_mut(w * 3).enumerate().for_each(|(j, row)| {
            for (i, px) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let p = inv.apply(Point::new(i as f64 + 0.5, j as f64 + 0.5));
                let rgb = scene.sample(p.x, p.y);
                *px = rgb.map(Rgb16::code_from_unit);
            }
        });
    }
    Rgb16 {
        width: size.width,
        height: size.height,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zncc(a: &Rgb16, b: &Rgb16) -> f64 {
        let n = a.data.len() as f64;
        let mean = |d: &[u16]| d.iter().map(|&v| v as f64).sum::<f64>() / n;
        let (ma, mb) = (mean(&a.data), mean(&b.data));
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (&x, &y) in a.data.iter().zip(&b.data) {
            let (x, y) = (x as f64 - ma, y as f64 - mb);
            ab += x * y;
            aa += x * x;
            bb += y * y;
        }
        ab / (aa * bb).sqrt()
    }

    const SIZE: Size = Size {
        width: 256,
        height: 256,
    };

    #[test]
    fn scene_render_is_deterministic() {
        let t = Transform::similarity(1.02, 0.01, 3.0, -2.0);
        let a = render(&Scene::new(5), SIZE, &t);
        let b = render(&Scene::new(5), SIZE, &t);
        assert_eq!(a, b);
        assert_eq!(
            Scene::new(5).sample(10.25, 33.5),
            Scene::new(5).sample(10.25, 33.5)
        );
        // The image has real content: not flat, and uses a wide range of values.
        let (lo, hi) = a
            .data
            .iter()
            .fold((u16::MAX, 0), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(hi - lo > 30_000, "range {lo}..{hi}");
    }

    #[test]
    fn scene_render_under_shift_matches_shifted_sampling() {
        let scene = Scene::new(11);
        let (dx, dy) = (7.25, -3.5);
        let img = render(&scene, SIZE, &Transform::translation(dx, dy));
        for (j, i) in [
            (0usize, 0usize),
            (10, 200),
            (128, 128),
            (255, 255),
            (77, 13),
        ] {
            let want = scene
                .sample(i as f64 + 0.5 - dx, j as f64 + 0.5 - dy)
                .map(Rgb16::code_from_unit);
            let at = (j * 256 + i) * 3;
            assert_eq!(img.data[at..at + 3], want, "pixel ({i}, {j})");
        }
        // A whole-image shift by an integer number of pixels moves the content exactly.
        let base = render(&scene, SIZE, &Transform::identity());
        let moved = render(&scene, SIZE, &Transform::translation(5.0, 3.0));
        for j in 3..256usize {
            for i in 5..256usize {
                let (a, b) = (((j - 3) * 256 + i - 5) * 3, (j * 256 + i) * 3);
                assert_eq!(base.data[a..a + 3], moved.data[b..b + 3]);
            }
        }
    }

    #[test]
    fn different_seeds_are_uncorrelated() {
        let id = Transform::identity();
        let a = render(&Scene::new(1), SIZE, &id);
        assert!((zncc(&a, &a) - 1.0).abs() < 1e-12);
        for other in [2u64, 3, 4, 1000] {
            let b = render(&Scene::new(other), SIZE, &id);
            let z = zncc(&a, &b);
            assert!(z.abs() < 0.3, "seed 1 vs {other}: ZNCC {z}");
        }
    }
}
