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
        let mut taps: Vec<f32> = (-radius..=radius)
            .map(|offset| (-(offset as f32 * offset as f32) / (2.0 * sigma * sigma)).exp())
            .collect();
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|tap| *tap /= sum);
        Self { taps }
    }

    /// The row sample at `x`, with `x` clamped into the row.
    fn sample_clamped(row: &[f32], x: isize) -> f32 {
        row[x.clamp(0, row.len() as isize - 1) as usize]
    }

    /// `out[x] = sum_k kernel[k] * row[clamp(x + k - r)]`, taps added in order of
    /// `tap_index`. The interior needs no clamping and runs as whole-row loops the
    /// compiler can vectorise; the borders clamp.
    fn convolve_row(&self, row: &[f32], out: &mut [f32]) {
        let kernel = &self.taps;
        let (width, reach) = (row.len(), kernel.len() / 2);
        let (lower, upper) = if width > 2 * reach {
            (reach, width - reach)
        } else {
            (0, 0)
        };
        for (x, output_value) in out.iter_mut().enumerate() {
            if x < lower || x >= upper {
                let mut accumulator = EmptySum::single();
                for (tap_index, weight) in kernel.iter().enumerate() {
                    accumulator += weight
                        * Self::sample_clamped(
                            row,
                            x as isize + tap_index as isize - reach as isize,
                        );
                }
                *output_value = accumulator;
            }
        }
        if upper > lower {
            let inner = &mut out[lower..upper];
            inner
                .iter_mut()
                .for_each(|output_value| *output_value = EmptySum::single());
            for (tap_index, &weight) in kernel.iter().enumerate() {
                let window = &row[lower + tap_index - reach..upper + tap_index - reach];
                for (output_value, &sample) in inner.iter_mut().zip(window) {
                    *output_value += weight * sample;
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
    /// The weights that resize `source_length` samples to `destination_length` samples.
    fn new(source_length: usize, destination_length: usize) -> Self {
        let scale = source_length as f64 / destination_length as f64;
        let taps = (0..destination_length)
            .map(|index| {
                let (start, stop) = (index as f64 * scale, (index + 1) as f64 * scale);
                let first = start.floor() as usize;
                let last = (stop.ceil() as usize).min(source_length);
                let weights = (first..last)
                    .map(|source_index| {
                        let overlap =
                            stop.min((source_index + 1) as f64) - start.max(source_index as f64);
                        (overlap / scale) as f32
                    })
                    .collect();
                (first, weights)
            })
            .collect();
        Self { taps }
    }
}

impl Plane {
    /// The plane with rows and columns swapped.
    fn transposed(&self) -> Plane {
        let (width, height) = (self.width as usize, self.height as usize);
        let mut data = vec![0.0; width * height];
        data.par_chunks_mut(height)
            .enumerate()
            .for_each(|(x, column)| {
                for (y, value) in column.iter_mut().enumerate() {
                    *value = self.data[y * width + x];
                }
            });
        Plane {
            width: self.height,
            height: self.width,
            data,
        }
    }

    /// Applies `map_row` to every row of the plane and returns the result, `out_width` wide.
    fn map_rows(&self, out_width: u32, map_row: impl Fn(&[f32], &mut [f32]) + Sync) -> Plane {
        let (width, output_width) = (self.width as usize, out_width as usize);
        let mut data = vec![0.0; output_width * self.height as usize];
        if output_width > 0 {
            data.par_chunks_mut(output_width)
                .zip(self.data.par_chunks(width))
                .for_each(|(out, row)| map_row(row, out));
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
        let reach = kernel_taps.len() / 2;
        let (width, height) = (self.width as usize, self.height as usize);
        // Horizontal pass, then vertical: the order of the transposing version.
        let horizontal = self.map_rows(self.width, |row, out| kernel.convolve_row(row, out));
        let mut data = vec![0.0f32; width * height];
        data.par_chunks_mut(width).enumerate().for_each(|(y, out)| {
            out.iter_mut()
                .for_each(|output_value| *output_value = EmptySum::single());
            for (tap_index, &weight) in kernel_taps.iter().enumerate() {
                let source_y = (y as isize + tap_index as isize - reach as isize)
                    .clamp(0, height as isize - 1) as usize;
                let source_row = &horizontal.data[source_y * width..][..width];
                for (output_value, &sample) in out.iter_mut().zip(source_row) {
                    *output_value += weight * sample;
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
            let mut accumulator: f64 = row[..(radius + 1).min(width)]
                .iter()
                .map(|&sample| sample as f64)
                .sum();
            for (x, output_value) in out.iter_mut().enumerate() {
                *output_value = accumulator as f32;
                if x + radius + 1 < width {
                    accumulator += row[x + radius + 1] as f64;
                }
                if x >= radius {
                    accumulator -= row[x - radius] as f64;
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
            let block_width = BLOCK.min(width - x0);
            for y in 0..height {
                data[y * width + x0..][..block_width]
                    .copy_from_slice(&out[y * block_width..][..block_width]);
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
        let column = |y: usize| &self.data[y * width + first_column..][..block_width];
        let mut accumulator: Vec<f64> = vec![EmptySum::double(); block_width];
        for y in 0..(radius + 1).min(height) {
            accumulator
                .iter_mut()
                .zip(column(y))
                .for_each(|(sum, &sample)| *sum += sample as f64);
        }
        let mut out = vec![0.0f32; block_width * height];
        for y in 0..height {
            for (output_value, sum) in out[y * block_width..][..block_width]
                .iter_mut()
                .zip(&accumulator)
            {
                *output_value = *sum as f32;
            }
            if y + radius + 1 < height {
                accumulator
                    .iter_mut()
                    .zip(column(y + radius + 1))
                    .for_each(|(sum, &sample)| *sum += sample as f64);
            }
            if y >= radius {
                accumulator
                    .iter_mut()
                    .zip(column(y - radius))
                    .for_each(|(sum, &sample)| *sum -= sample as f64);
            }
        }
        out
    }

    /// Sum of each 2 x 2 block; an odd trailing row or column is dropped.
    pub fn downsample2x2_sum(&self) -> Plane {
        let (width, height) = (self.width as usize, self.height as usize);
        let (output_width, output_height) = (width / 2, height / 2);
        let mut data = vec![0.0; output_width * output_height];
        if output_width > 0 {
            data.par_chunks_mut(output_width)
                .enumerate()
                .for_each(|(y, out)| {
                    let (upper_row, lower_row) = (
                        &self.data[2 * y * width..],
                        &self.data[(2 * y + 1) * width..],
                    );
                    for (x, output_value) in out.iter_mut().enumerate() {
                        *output_value = upper_row[2 * x]
                            + upper_row[2 * x + 1]
                            + lower_row[2 * x]
                            + lower_row[2 * x + 1];
                    }
                });
        }
        Plane {
            width: output_width as u32,
            height: output_height as u32,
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
        let horizontal_weights = AreaWeights::new(self.width as usize, width as usize).taps;
        let horizontal = self.map_rows(width, |row, out| {
            for (output_value, (first, weights)) in out.iter_mut().zip(&horizontal_weights) {
                *output_value = weights
                    .iter()
                    .enumerate()
                    .map(|(tap_index, weights)| weights * row[first + tap_index])
                    .sum();
            }
        });
        let vertical_weights = AreaWeights::new(self.height as usize, height as usize).taps;
        let transposed = horizontal.transposed();
        let vertical = transposed.map_rows(height, |column, out| {
            for (output_value, (first, weights)) in out.iter_mut().zip(&vertical_weights) {
                *output_value = weights
                    .iter()
                    .enumerate()
                    .map(|(tap_index, weights)| weights * column[first + tap_index])
                    .sum();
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
                .map(|index| {
                    let hash = (index ^ seed).wrapping_mul(2_654_435_761).rotate_left(13);
                    (hash >> 8) as f32 / (1u32 << 24) as f32
                })
                .collect();
            Plane::new(width, height, data).unwrap()
        }

        /// The transposing implementation this module used before, kept as the
        /// reference the fast filters must equal bit for bit.
        fn gaussian_blur(plane: &Plane, sigma: f32) -> Plane {
            if sigma <= 0.0 || plane.width == 0 || plane.height == 0 {
                return plane.clone();
            }
            let kernel = GaussianKernel::new(sigma).taps;
            let reach = (kernel.len() / 2) as isize;
            let pass = |source: &Plane| {
                source.map_rows(source.width, |row, out| {
                    for (x, output_value) in out.iter_mut().enumerate() {
                        *output_value = kernel
                            .iter()
                            .enumerate()
                            .map(|(tap_index, weight)| {
                                weight
                                    * GaussianKernel::sample_clamped(
                                        row,
                                        x as isize + tap_index as isize - reach,
                                    )
                            })
                            .sum();
                    }
                })
            };
            pass(&pass(plane).transposed()).transposed()
        }

        /// The transposing box sum, the reference of `Plane::box_sum`.
        fn box_sum(plane: &Plane, radius: u32) -> Plane {
            let reach = radius as usize;
            let pass = |source: &Plane| {
                source.map_rows(source.width, |row, out| {
                    let width = row.len();
                    let mut accumulator: f64 = row[..(reach + 1).min(width)]
                        .iter()
                        .map(|&sample| sample as f64)
                        .sum();
                    for (x, output_value) in out.iter_mut().enumerate() {
                        *output_value = accumulator as f32;
                        if x + reach + 1 < width {
                            accumulator += row[x + reach + 1] as f64;
                        }
                        if x >= reach {
                            accumulator -= row[x - reach] as f64;
                        }
                    }
                })
            };
            pass(&pass(plane).transposed()).transposed()
        }

        /// The bit patterns of a plane's samples.
        fn bits(plane: &Plane) -> Vec<u32> {
            plane.data.iter().map(|value| value.to_bits()).collect()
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
        for (index, &(width, height)) in SIZES.iter().enumerate() {
            // Signed values too, as the Laplacian feeds the blur.
            let mut plane = Reference::noise(width, height, 7 + index as u32);
            plane.data.iter_mut().for_each(|value| *value -= 0.4);
            for sigma in [1.0f32, 2.0, 2.5] {
                assert_eq!(
                    Reference::bits(&plane.gaussian_blur(sigma)),
                    Reference::bits(&Reference::gaussian_blur(&plane, sigma)),
                    "{w}x{h} sigma {sigma}",
                    h = height,
                    w = width
                );
            }
        }
    }

    /// The fast box sum equals the transposing reference bit for bit.
    #[test]
    fn fast_box_sum_is_bit_identical_to_reference() {
        for (index, &(width, height)) in SIZES.iter().enumerate() {
            let plane = Reference::noise(width, height, 31 + index as u32);
            for radius in [1u32, 4, 16] {
                assert_eq!(
                    Reference::bits(&plane.box_sum(radius)),
                    Reference::bits(&Reference::box_sum(&plane, radius)),
                    "{w}x{h} radius {radius}",
                    h = height,
                    w = width
                );
            }
        }
    }

    /// The blur keeps the mean and has the variance of its sigma.
    #[test]
    fn gaussian_blur_preserves_mean_and_matches_analytic_sigma() {
        // Impulse response: its variance along each axis is sigma^2 within 2%.
        for sigma in [1.5f32, 3.0, 6.0] {
            let side = 81u32;
            let mut plane = Plane::new(side, side, vec![0.0; (side * side) as usize]).unwrap();
            let centre = (side / 2) as usize;
            plane.data[centre * side as usize + centre] = 1.0;
            let blurred = plane.gaussian_blur(sigma);
            let total: f64 = blurred.data.iter().map(|&value| value as f64).sum();
            assert!((total - 1.0).abs() < 1e-5, "sigma {sigma}: sum {total}");
            let (mut variance_x, mut variance_y) = (0.0f64, 0.0f64);
            for y in 0..side as usize {
                for x in 0..side as usize {
                    let value = blurred.data[y * side as usize + x] as f64;
                    variance_x += value * (x as f64 - centre as f64).powi(2);
                    variance_y += value * (y as f64 - centre as f64).powi(2);
                }
            }
            let want = (sigma * sigma) as f64;
            assert!(
                (variance_x / want - 1.0).abs() < 0.02,
                "sigma {sigma}: var x {vx}",
                vx = variance_x
            );
            assert!(
                (variance_y / want - 1.0).abs() < 0.02,
                "sigma {sigma}: var y {vy}",
                vy = variance_y
            );
        }
        // Mean of a textured image is preserved when the texture is away from the edges.
        let mut plane = Plane::new(64, 48, vec![0.0; 64 * 48]).unwrap();
        let inner = Reference::noise(24, 16, 7);
        for y in 0..16usize {
            for x in 0..24usize {
                plane.data[(16 + y) * 64 + 20 + x] = inner.data[y * 24 + x];
            }
        }
        let mean = |other: &Plane| {
            other.data.iter().map(|&value| value as f64).sum::<f64>() / other.data.len() as f64
        };
        let blurred = plane.gaussian_blur(2.0);
        assert!((mean(&blurred) - mean(&plane)).abs() < 1e-6 * mean(&plane).max(1.0));
        // Not an identity: the blur changed the pixels.
        assert_ne!(blurred.data, plane.data);
    }

    /// The box sum equals the sum over each window written out.
    #[test]
    fn box_sum_matches_naive() {
        let plane = Reference::noise(23, 17, 3);
        for radius in [0u32, 1, 3, 30] {
            let got = plane.box_sum(radius);
            let reach = radius as i64;
            for y in 0..17i64 {
                for x in 0..23i64 {
                    let mut naive = 0.0f64;
                    for neighbour_y in (y - reach).max(0)..=(y + reach).min(16) {
                        for neighbour_x in (x - reach).max(0)..=(x + reach).min(22) {
                            naive += plane.data[(neighbour_y * 23 + neighbour_x) as usize] as f64;
                        }
                    }
                    let value = got.data[(y * 23 + x) as usize] as f64;
                    assert!(
                        (value - naive).abs() < 1e-4,
                        "r {radius} at ({x},{y}): {g} vs {naive}",
                        g = value
                    );
                }
            }
        }
    }

    /// The 2 x 2 sum is exact and the area resize is the block mean.
    #[test]
    fn downsample2x2_sum_is_exact() {
        // Integer-valued input: every block sum is exactly representable.
        let data: Vec<f32> = (0..7 * 5).map(|index| (index * 3 % 11) as f32).collect();
        let plane = Plane::new(7, 5, data.clone()).unwrap();
        let downsampled = plane.downsample2x2_sum();
        assert_eq!((downsampled.width, downsampled.height), (3, 2));
        for y in 0..2usize {
            for x in 0..3usize {
                let at = |offset_x: usize, offset_y: usize| {
                    data[(2 * y + offset_y) * 7 + 2 * x + offset_x]
                };
                let want = at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1);
                assert_eq!(downsampled.data[y * 3 + x], want);
            }
        }
        // `resize_area` to half size is the block mean.
        let even = Plane::new(8, 6, (0..48).map(|index| (index % 13) as f32).collect()).unwrap();
        let sums = even.downsample2x2_sum();
        let means = even.resize_area(4, 3);
        for (mean, sum) in means.data.iter().zip(&sums.data) {
            assert!((mean - sum / 4.0).abs() < 1e-5);
        }
        // Constant planes stay constant at a non-integer ratio.
        let flat = Plane::new(10, 7, vec![0.25; 70]).unwrap();
        assert!(
            flat.resize_area(4, 3)
                .data
                .iter()
                .all(|&value| (value - 0.25).abs() < 1e-6)
        );
    }
}
