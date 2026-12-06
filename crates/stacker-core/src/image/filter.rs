//! Separable filters on `Plane`, parallel over rows.

use super::Plane;
use rayon::prelude::*;

/// The values an empty `Iterator::sum` starts from, so sums built by hand keep the bits of the
/// iterator sums they replace.
struct EmptySum;

impl EmptySum {
    /// The start of an `f32` sum.
    fn single() -> f32 {
        std::iter::empty::<f32>().sum()
    }

    /// The start of an `f64` sum.
    fn double() -> f64 {
        std::iter::empty::<f64>().sum()
    }
}

/// A normalised Gaussian kernel truncated at four sigma.
struct GaussianKernel {
    taps: Vec<f32>,
}

impl GaussianKernel {
    /// The kernel of standard deviation `sigma`.
    fn new(sigma: f32) -> Self {
        let radius = (4.0 * sigma).ceil().max(1.0) as isize;
        let mut k: Vec<f32> = (-radius..=radius)
            .map(|i| (-(i as f32 * i as f32) / (2.0 * sigma * sigma)).exp())
            .collect();
        let sum: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= sum);
        Self { taps: k }
    }

    /// The row sample at `x`, with `x` clamped into the row.
    fn sample_clamped(row: &[f32], x: isize) -> f32 {
        row[x.clamp(0, row.len() as isize - 1) as usize]
    }

    /// `out[x] = sum_k kernel[k] * row[clamp(x + k - r)]`, taps added in order of
    /// `k`. The interior needs no clamping and runs as whole-row loops the
    /// compiler can vectorise; the borders clamp.
    fn convolve_row(&self, row: &[f32], out: &mut [f32]) {
        let kernel = &self.taps;
        let (w, r) = (row.len(), kernel.len() / 2);
        let (lo, hi) = if w > 2 * r { (r, w - r) } else { (0, 0) };
        for (x, o) in out.iter_mut().enumerate() {
            if x < lo || x >= hi {
                let mut acc = EmptySum::single();
                for (k, wk) in kernel.iter().enumerate() {
                    acc += wk * Self::sample_clamped(row, x as isize + k as isize - r as isize);
                }
                *o = acc;
            }
        }
        if hi > lo {
            let inner = &mut out[lo..hi];
            inner.iter_mut().for_each(|o| *o = EmptySum::single());
            for (k, &wk) in kernel.iter().enumerate() {
                let src = &row[lo + k - r..hi + k - r];
                for (o, &v) in inner.iter_mut().zip(src) {
                    *o += wk * v;
                }
            }
        }
    }
}

/// Weights of the source samples under each destination sample of a box (area) resize:
/// `(first source index, weights)`.
struct AreaWeights {
    taps: Vec<(usize, Vec<f32>)>,
}

impl AreaWeights {
    /// The weights that resize `src` samples to `dst` samples.
    fn new(src: usize, dst: usize) -> Self {
        let scale = src as f64 / dst as f64;
        let taps = (0..dst)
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
            .collect();
        Self { taps }
    }
}

impl Plane {
    /// The plane with rows and columns swapped.
    fn transposed(&self) -> Plane {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut data = vec![0.0; w * h];
        data.par_chunks_mut(h).enumerate().for_each(|(x, col)| {
            for (y, v) in col.iter_mut().enumerate() {
                *v = self.data[y * w + x];
            }
        });
        Plane {
            width: self.height,
            height: self.width,
            data,
        }
    }

    /// Applies `f` to every row of the plane and returns the result, `out_width` wide.
    fn map_rows(&self, out_width: u32, f: impl Fn(&[f32], &mut [f32]) + Sync) -> Plane {
        let (w, ow) = (self.width as usize, out_width as usize);
        let mut data = vec![0.0; ow * self.height as usize];
        if ow > 0 {
            data.par_chunks_mut(ow)
                .zip(self.data.par_chunks(w))
                .for_each(|(out, row)| f(row, out));
        }
        Plane {
            width: out_width,
            height: self.height,
            data,
        }
    }

    /// Gaussian blur with edge replication. `sigma <= 0` returns a copy.
    pub fn gaussian_blur(&self, sigma: f32) -> Plane {
        if sigma <= 0.0 || self.width == 0 || self.height == 0 {
            return self.clone();
        }
        let kernel = GaussianKernel::new(sigma);
        let kernel_taps = &kernel.taps;
        let r = kernel_taps.len() / 2;
        let (w, h) = (self.width as usize, self.height as usize);
        // Horizontal pass, then vertical: the order of the transposing version.
        let horizontal = self.map_rows(self.width, |row, out| kernel.convolve_row(row, out));
        let mut data = vec![0.0f32; w * h];
        data.par_chunks_mut(w).enumerate().for_each(|(y, out)| {
            out.iter_mut().for_each(|o| *o = EmptySum::single());
            for (k, &wk) in kernel_taps.iter().enumerate() {
                let yy = (y as isize + k as isize - r as isize).clamp(0, h as isize - 1) as usize;
                let src = &horizontal.data[yy * w..][..w];
                for (o, &v) in out.iter_mut().zip(src) {
                    *o += wk * v;
                }
            }
        });
        Plane {
            width: self.width,
            height: self.height,
            data,
        }
    }

    /// Sum over the `(2 * radius + 1)` square window around each pixel. Window
    /// parts outside the image are left out of the sum.
    pub fn box_sum(&self, radius: u32) -> Plane {
        let horizontal = self.box_sum_rows(radius);
        if self.width == 0 || self.height == 0 {
            return horizontal;
        }
        horizontal.box_sum_columns(radius)
    }

    /// The row pass of `box_sum`: each pixel becomes the sum of its row window.
    fn box_sum_rows(&self, radius: u32) -> Plane {
        let radius = radius as usize;
        self.map_rows(self.width, |row, out| {
            // Running sum in f64 so long rows do not drift.
            let width = row.len();
            let mut acc: f64 = row[..(radius + 1).min(width)]
                .iter()
                .map(|&v| v as f64)
                .sum();
            for (x, o) in out.iter_mut().enumerate() {
                *o = acc as f32;
                if x + radius + 1 < width {
                    acc += row[x + radius + 1] as f64;
                }
                if x >= radius {
                    acc -= row[x - radius] as f64;
                }
            }
        })
    }

    /// The column pass of `box_sum`: a running sum per column, columns in parallel blocks.
    fn box_sum_columns(&self, radius: u32) -> Plane {
        let radius = radius as usize;
        let (width, height) = (self.width as usize, self.height as usize);
        const BLOCK: usize = 256;
        let blocks: Vec<(usize, Vec<f32>)> = (0..width)
            .step_by(BLOCK)
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|x0| {
                (
                    x0,
                    self.box_sum_column_block(x0, BLOCK.min(width - x0), radius),
                )
            })
            .collect();
        let mut data = vec![0.0f32; width * height];
        for (x0, out) in blocks {
            let bw = BLOCK.min(width - x0);
            for y in 0..height {
                data[y * width + x0..][..bw].copy_from_slice(&out[y * bw..][..bw]);
            }
        }
        Plane {
            width: self.width,
            height: self.height,
            data,
        }
    }

    /// The column sums of the `block_width` columns from `first_column`, as a `block_width` wide block of all rows.
    fn box_sum_column_block(
        &self,
        first_column: usize,
        block_width: usize,
        radius: usize,
    ) -> Vec<f32> {
        let (width, height) = (self.width as usize, self.height as usize);
        let src = |y: usize| &self.data[y * width + first_column..][..block_width];
        let mut acc: Vec<f64> = vec![EmptySum::double(); block_width];
        for y in 0..(radius + 1).min(height) {
            acc.iter_mut()
                .zip(src(y))
                .for_each(|(a, &v)| *a += v as f64);
        }
        let mut out = vec![0.0f32; block_width * height];
        for y in 0..height {
            for (o, a) in out[y * block_width..][..block_width].iter_mut().zip(&acc) {
                *o = *a as f32;
            }
            if y + radius + 1 < height {
                acc.iter_mut()
                    .zip(src(y + radius + 1))
                    .for_each(|(a, &v)| *a += v as f64);
            }
            if y >= radius {
                acc.iter_mut()
                    .zip(src(y - radius))
                    .for_each(|(a, &v)| *a -= v as f64);
            }
        }
        out
    }

    /// Sum of each 2 x 2 block; an odd trailing row or column is dropped.
    pub fn downsample2x2_sum(&self) -> Plane {
        let (w, h) = (self.width as usize, self.height as usize);
        let (ow, oh) = (w / 2, h / 2);
        let mut data = vec![0.0; ow * oh];
        if ow > 0 {
            data.par_chunks_mut(ow).enumerate().for_each(|(y, out)| {
                let (r0, r1) = (&self.data[2 * y * w..], &self.data[(2 * y + 1) * w..]);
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

    /// Area-average resize to `width` x `height`.
    pub fn resize_area(&self, width: u32, height: u32) -> Plane {
        if width == 0 || height == 0 || self.width == 0 || self.height == 0 {
            return Plane {
                width,
                height,
                data: vec![0.0; width as usize * height as usize],
            };
        }
        let wx = AreaWeights::new(self.width as usize, width as usize).taps;
        let horizontal = self.map_rows(width, |row, out| {
            for (o, (first, w)) in out.iter_mut().zip(&wx) {
                *o = w.iter().enumerate().map(|(k, w)| w * row[first + k]).sum();
            }
        });
        let wy = AreaWeights::new(self.height as usize, height as usize).taps;
        let t = horizontal.transposed();
        let vertical = t.map_rows(height, |col, out| {
            for (o, (first, w)) in out.iter_mut().zip(&wy) {
                *o = w.iter().enumerate().map(|(k, w)| w * col[first + k]).sum();
            }
        });
        vertical.transposed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test inputs and the slow reference filters the fast ones are compared with.
    struct Reference;

    impl Reference {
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

        /// The transposing implementation this module used before, kept as the
        /// reference the fast filters must equal bit for bit.
        fn gaussian_blur(p: &Plane, sigma: f32) -> Plane {
            if sigma <= 0.0 || p.width == 0 || p.height == 0 {
                return p.clone();
            }
            let kernel = GaussianKernel::new(sigma).taps;
            let r = (kernel.len() / 2) as isize;
            let pass = |src: &Plane| {
                src.map_rows(src.width, |row, out| {
                    for (x, o) in out.iter_mut().enumerate() {
                        *o = kernel
                            .iter()
                            .enumerate()
                            .map(|(k, w)| {
                                w * GaussianKernel::sample_clamped(row, x as isize + k as isize - r)
                            })
                            .sum();
                    }
                })
            };
            pass(&pass(p).transposed()).transposed()
        }

        /// The transposing box sum, the reference of `Plane::box_sum`.
        fn box_sum(p: &Plane, radius: u32) -> Plane {
            let r = radius as usize;
            let pass = |src: &Plane| {
                src.map_rows(src.width, |row, out| {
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
            pass(&pass(p).transposed()).transposed()
        }

        /// The bit patterns of a plane's samples.
        fn bits(p: &Plane) -> Vec<u32> {
            p.data.iter().map(|v| v.to_bits()).collect()
        }
    }

    /// Odd sizes, among them below the kernel radius of the largest filters.
    const SIZES: [(u32, u32); 8] = [
        (1, 1),
        (3, 5),
        (7, 2),
        (13, 9),
        (33, 17),
        (64, 3),
        (101, 67),
        (300, 41),
    ];

    /// The fast blur equals the transposing reference bit for bit.
    #[test]
    fn fast_gaussian_blur_is_bit_identical_to_reference() {
        for (i, &(w, h)) in SIZES.iter().enumerate() {
            // Signed values too, as the Laplacian feeds the blur.
            let mut p = Reference::noise(w, h, 7 + i as u32);
            p.data.iter_mut().for_each(|v| *v -= 0.4);
            for sigma in [1.0f32, 2.0, 2.5] {
                assert_eq!(
                    Reference::bits(&p.gaussian_blur(sigma)),
                    Reference::bits(&Reference::gaussian_blur(&p, sigma)),
                    "{w}x{h} sigma {sigma}"
                );
            }
        }
    }

    /// The fast box sum equals the transposing reference bit for bit.
    #[test]
    fn fast_box_sum_is_bit_identical_to_reference() {
        for (i, &(w, h)) in SIZES.iter().enumerate() {
            let p = Reference::noise(w, h, 31 + i as u32);
            for radius in [1u32, 4, 16] {
                assert_eq!(
                    Reference::bits(&p.box_sum(radius)),
                    Reference::bits(&Reference::box_sum(&p, radius)),
                    "{w}x{h} radius {radius}"
                );
            }
        }
    }

    /// The blur keeps the mean and has the variance of its sigma.
    #[test]
    fn gaussian_blur_preserves_mean_and_matches_analytic_sigma() {
        // Impulse response: its variance along each axis is sigma^2 within 2%.
        for sigma in [1.5f32, 3.0, 6.0] {
            let n = 81u32;
            let mut p = Plane::new(n, n, vec![0.0; (n * n) as usize]).unwrap();
            let c = (n / 2) as usize;
            p.data[c * n as usize + c] = 1.0;
            let b = p.gaussian_blur(sigma);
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
        let inner = Reference::noise(24, 16, 7);
        for y in 0..16usize {
            for x in 0..24usize {
                p.data[(16 + y) * 64 + 20 + x] = inner.data[y * 24 + x];
            }
        }
        let mean = |q: &Plane| q.data.iter().map(|&v| v as f64).sum::<f64>() / q.data.len() as f64;
        let b = p.gaussian_blur(2.0);
        assert!((mean(&b) - mean(&p)).abs() < 1e-6 * mean(&p).max(1.0));
        // Not an identity: the blur changed the pixels.
        assert_ne!(b.data, p.data);
    }

    /// The box sum equals the sum over each window written out.
    #[test]
    fn box_sum_matches_naive() {
        let p = Reference::noise(23, 17, 3);
        for radius in [0u32, 1, 3, 30] {
            let got = p.box_sum(radius);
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

    /// The 2 x 2 sum is exact and the area resize is the block mean.
    #[test]
    fn downsample2x2_sum_is_exact() {
        // Integer-valued input: every block sum is exactly representable.
        let data: Vec<f32> = (0..7 * 5).map(|i| (i * 3 % 11) as f32).collect();
        let p = Plane::new(7, 5, data.clone()).unwrap();
        let d = p.downsample2x2_sum();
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
        let sums = even.downsample2x2_sum();
        let means = even.resize_area(4, 3);
        for (m, s) in means.data.iter().zip(&sums.data) {
            assert!((m - s / 4.0).abs() < 1e-5);
        }
        // Constant planes stay constant at a non-integer ratio.
        let flat = Plane::new(10, 7, vec![0.25; 70]).unwrap();
        assert!(
            flat.resize_area(4, 3)
                .data
                .iter()
                .all(|&v| (v - 0.25).abs() < 1e-6)
        );
    }
}
