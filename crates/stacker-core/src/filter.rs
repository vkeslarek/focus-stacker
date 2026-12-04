//! Separable filters on `Plane`, parallel over rows.

use crate::image::Plane;
use rayon::prelude::*;

fn sample_clamped(row: &[f32], x: isize) -> f32 {
    row[x.clamp(0, row.len() as isize - 1) as usize]
}

/// Normalised Gaussian kernel truncated at four sigma.
fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let radius = (4.0 * sigma).ceil().max(1.0) as isize;
    let mut k: Vec<f32> = (-radius..=radius)
        .map(|i| (-(i as f32 * i as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    k
}

fn transpose(p: &Plane) -> Plane {
    let (w, h) = (p.width as usize, p.height as usize);
    let mut data = vec![0.0; w * h];
    data.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
        for (y, v) in col.iter_mut().enumerate() {
            *v = p.data[y * w + x];
        }
    });
    Plane {
        width: p.height,
        height: p.width,
        data,
    }
}

/// Applies `f` to every row of `p` and returns the result.
fn map_rows(p: &Plane, out_width: u32, f: impl Fn(&[f32], &mut [f32]) + Sync) -> Plane {
    let (w, ow) = (p.width as usize, out_width as usize);
    let mut data = vec![0.0; ow * p.height as usize];
    if ow > 0 {
        data.par_chunks_mut(ow)
            .zip(p.data.par_chunks(w))
            .for_each(|(out, row)| f(row, out));
    }
    Plane {
        width: out_width,
        height: p.height,
        data,
    }
}

/// Gaussian blur with edge replication. `sigma <= 0` returns a copy.
pub fn gaussian_blur(p: &Plane, sigma: f32) -> Plane {
    if sigma <= 0.0 || p.width == 0 || p.height == 0 {
        return p.clone();
    }
    let kernel = gaussian_kernel(sigma);
    let r = (kernel.len() / 2) as isize;
    let pass = |src: &Plane| {
        map_rows(src, src.width, |row, out| {
            for (x, o) in out.iter_mut().enumerate() {
                *o = kernel
                    .iter()
                    .enumerate()
                    .map(|(k, w)| w * sample_clamped(row, x as isize + k as isize - r))
                    .sum();
            }
        })
    };
    transpose(&pass(&transpose(&pass(p))))
}

/// Sum over the `(2 * radius + 1)` square window around each pixel. Window
/// parts outside the image are left out of the sum.
pub fn box_sum(p: &Plane, radius: u32) -> Plane {
    let r = radius as usize;
    let pass = |src: &Plane| {
        map_rows(src, src.width, |row, out| {
            // Running sum in f64 so long rows do not drift.
            let w = row.len();
            let mut acc: f64 = row[..(r + 1).min(w)].iter().map(|&v| v as f64).sum();
            for (x, o) in out.iter_mut().enumerate() {
                *o = acc as f32;
                if x + r + 1 < w {
                    acc += row[x + r + 1] as f64;
                }
                if x >= r {
                    acc -= row[x - r] as f64;
                }
            }
        })
    };
    transpose(&pass(&transpose(&pass(p))))
}

/// Sum of each 2 x 2 block; an odd trailing row or column is dropped.
pub fn downsample2x2_sum(p: &Plane) -> Plane {
    let (w, h) = (p.width as usize, p.height as usize);
    let (ow, oh) = (w / 2, h / 2);
    let mut data = vec![0.0; ow * oh];
    if ow > 0 {
        data.par_chunks_mut(ow).enumerate().for_each(|(y, out)| {
            let (r0, r1) = (&p.data[2 * y * w..], &p.data[(2 * y + 1) * w..]);
            for (x, o) in out.iter_mut().enumerate() {
                *o = r0[2 * x] + r0[2 * x + 1] + r1[2 * x] + r1[2 * x + 1];
            }
        });
    }
    Plane {
        width: ow as u32,
        height: oh as u32,
        data,
    }
}

/// Weights of the source samples under each destination sample of a box
/// (area) resize: `(first source index, weights)`.
fn area_weights(src: usize, dst: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = src as f64 / dst as f64;
    (0..dst)
        .map(|i| {
            let (a, b) = (i as f64 * scale, (i + 1) as f64 * scale);
            let first = a.floor() as usize;
            let last = (b.ceil() as usize).min(src);
            let w = (first..last)
                .map(|s| {
                    let overlap = b.min((s + 1) as f64) - a.max(s as f64);
                    (overlap / scale) as f32
                })
                .collect();
            (first, w)
        })
        .collect()
}

/// Area-average resize to `width` x `height`.
pub fn resize_area(p: &Plane, width: u32, height: u32) -> Plane {
    if width == 0 || height == 0 || p.width == 0 || p.height == 0 {
        return Plane {
            width,
            height,
            data: vec![0.0; width as usize * height as usize],
        };
    }
    let wx = area_weights(p.width as usize, width as usize);
    let horizontal = map_rows(p, width, |row, out| {
        for (o, (first, w)) in out.iter_mut().zip(&wx) {
            *o = w.iter().enumerate().map(|(k, w)| w * row[first + k]).sum();
        }
    });
    let wy = area_weights(p.height as usize, height as usize);
    let t = transpose(&horizontal);
    let vertical = map_rows(&t, height, |col, out| {
        for (o, (first, w)) in out.iter_mut().zip(&wy) {
            *o = w.iter().enumerate().map(|(k, w)| w * col[first + k]).sum();
        }
    });
    transpose(&vertical)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pseudo-random values in [0, 1).
    fn noise(width: u32, height: u32, seed: u32) -> Plane {
        let data = (0..width * height)
            .map(|i| {
                let v = (i ^ seed).wrapping_mul(2_654_435_761).rotate_left(13);
                (v >> 8) as f32 / (1u32 << 24) as f32
            })
            .collect();
        Plane::new(width, height, data).unwrap()
    }

    #[test]
    fn gaussian_blur_preserves_mean_and_matches_analytic_sigma() {
        // Impulse response: its variance along each axis is sigma^2 within 2%.
        for sigma in [1.5f32, 3.0, 6.0] {
            let n = 81u32;
            let mut p = Plane::new(n, n, vec![0.0; (n * n) as usize]).unwrap();
            let c = (n / 2) as usize;
            p.data[c * n as usize + c] = 1.0;
            let b = gaussian_blur(&p, sigma);
            let total: f64 = b.data.iter().map(|&v| v as f64).sum();
            assert!((total - 1.0).abs() < 1e-5, "sigma {sigma}: sum {total}");
            let (mut vx, mut vy) = (0.0f64, 0.0f64);
            for y in 0..n as usize {
                for x in 0..n as usize {
                    let v = b.data[y * n as usize + x] as f64;
                    vx += v * (x as f64 - c as f64).powi(2);
                    vy += v * (y as f64 - c as f64).powi(2);
                }
            }
            let want = (sigma * sigma) as f64;
            assert!((vx / want - 1.0).abs() < 0.02, "sigma {sigma}: var x {vx}");
            assert!((vy / want - 1.0).abs() < 0.02, "sigma {sigma}: var y {vy}");
        }
        // Mean of a textured image is preserved when the texture is away from the edges.
        let mut p = Plane::new(64, 48, vec![0.0; 64 * 48]).unwrap();
        let inner = noise(24, 16, 7);
        for y in 0..16usize {
            for x in 0..24usize {
                p.data[(16 + y) * 64 + 20 + x] = inner.data[y * 24 + x];
            }
        }
        let mean = |q: &Plane| q.data.iter().map(|&v| v as f64).sum::<f64>() / q.data.len() as f64;
        let b = gaussian_blur(&p, 2.0);
        assert!((mean(&b) - mean(&p)).abs() < 1e-6 * mean(&p).max(1.0));
        // Not an identity: the blur changed the pixels.
        assert_ne!(b.data, p.data);
    }

    #[test]
    fn box_sum_matches_naive() {
        let p = noise(23, 17, 3);
        for radius in [0u32, 1, 3, 30] {
            let got = box_sum(&p, radius);
            let r = radius as i64;
            for y in 0..17i64 {
                for x in 0..23i64 {
                    let mut naive = 0.0f64;
                    for yy in (y - r).max(0)..=(y + r).min(16) {
                        for xx in (x - r).max(0)..=(x + r).min(22) {
                            naive += p.data[(yy * 23 + xx) as usize] as f64;
                        }
                    }
                    let g = got.data[(y * 23 + x) as usize] as f64;
                    assert!(
                        (g - naive).abs() < 1e-4,
                        "r {radius} at ({x},{y}): {g} vs {naive}"
                    );
                }
            }
        }
    }

    #[test]
    fn downsample2x2_sum_is_exact() {
        // Integer-valued input: every block sum is exactly representable.
        let data: Vec<f32> = (0..7 * 5).map(|i| (i * 3 % 11) as f32).collect();
        let p = Plane::new(7, 5, data.clone()).unwrap();
        let d = downsample2x2_sum(&p);
        assert_eq!((d.width, d.height), (3, 2));
        for y in 0..2usize {
            for x in 0..3usize {
                let at = |dx: usize, dy: usize| data[(2 * y + dy) * 7 + 2 * x + dx];
                let want = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                assert_eq!(d.data[y * 3 + x], want);
            }
        }
        // `resize_area` to half size is the block mean.
        let even = Plane::new(8, 6, (0..48).map(|i| (i % 13) as f32).collect()).unwrap();
        let sums = downsample2x2_sum(&even);
        let means = resize_area(&even, 4, 3);
        for (m, s) in means.data.iter().zip(&sums.data) {
            assert!((m - s / 4.0).abs() < 1e-5);
        }
        // Constant planes stay constant at a non-integer ratio.
        let flat = Plane::new(10, 7, vec![0.25; 70]).unwrap();
        assert!(
            resize_area(&flat, 4, 3)
                .data
                .iter()
                .all(|&v| (v - 0.25).abs() < 1e-6)
        );
    }
}
