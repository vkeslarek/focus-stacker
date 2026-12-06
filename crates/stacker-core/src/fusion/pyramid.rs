//! Laplacian pyramids (Burt & Adelson 1983) of float strips.

use crate::image::StripF32;
use crate::{Error, Result};
use rayon::prelude::*;

/// The Laplacian levels `0 .. levels` and, last, the Gaussian base at level
/// `levels`. Level `l` has `ceil(n / 2^l)` samples along each axis.
#[derive(Clone, Debug, PartialEq)]
pub struct LaplacianPyramid {
    /// The Laplacian levels, finest first, then the Gaussian base.
    pub levels: Vec<StripF32>,
}

impl LaplacianPyramid {
    /// The binomial 5-tap low-pass kernel that reduces a level.
    const KERNEL: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];

    /// Rows above and below a strip that the coefficients of a `levels`-level
    /// pyramid read, as a multiple of `2^levels` (design.md "Strip equivalence").
    pub fn halo(levels: u32) -> u32 {
        1 << (levels + 2)
    }

    /// `index` clamped into `0..n`.
    fn clamp_index(index: isize, length: usize) -> usize {
        index.clamp(0, length as isize - 1) as usize
    }

    /// The horizontal pass of [`Self::reduce`]: every row filtered and decimated to
    /// `output_width` columns.
    fn reduce_horizontal(strip: &StripF32, output_width: usize) -> Vec<f32> {
        let (width, height, channels) = (
            strip.width as usize,
            strip.rows as usize,
            strip.channels as usize,
        );
        let mut horizontal = vec![0.0f32; output_width * height * channels];
        if output_width > 0 {
            horizontal
                .par_chunks_mut(output_width * channels)
                .enumerate()
                .for_each(|(y, out)| {
                    let row = &strip.data[y * width * channels..][..width * channels];
                    for x in 0..output_width {
                        for channel in 0..channels {
                            out[x * channels + channel] = (0..5)
                                .map(|tap| {
                                    Self::KERNEL[tap]
                                        * row[Self::clamp_index(
                                            2 * x as isize + tap as isize - 2,
                                            width,
                                        ) * channels
                                            + channel]
                                })
                                .sum();
                        }
                    }
                });
        }
        horizontal
    }

    /// Smooths with the 5-tap binomial kernel and keeps every second sample of
    /// each axis, starting at the first. Edges repeat the border sample.
    pub fn reduce(strip: &StripF32) -> StripF32 {
        let (width, height, channels) = (
            strip.width as usize,
            strip.rows as usize,
            strip.channels as usize,
        );
        let (output_width, output_height) = (width.div_ceil(2), height.div_ceil(2));
        let horizontal = Self::reduce_horizontal(strip, output_width);
        // Vertical pass, decimating rows.
        let mut data = vec![0.0f32; output_width * output_height * channels];
        if output_width > 0 {
            data.par_chunks_mut(output_width * channels)
                .enumerate()
                .for_each(|(y, out)| {
                    for (column, output_value) in out.iter_mut().enumerate() {
                        *output_value = (0..5)
                            .map(|tap| {
                                Self::KERNEL[tap]
                                    * horizontal[Self::clamp_index(
                                        2 * y as isize + tap as isize - 2,
                                        height,
                                    ) * output_width
                                        * channels
                                        + column]
                            })
                            .sum();
                    }
                });
        }
        StripF32 {
            y0: strip.y0 / 2,
            rows: output_height as u32,
            width: output_width as u32,
            channels: strip.channels,
            data,
        }
    }

    /// The coarse sample and the weights of the three coarse samples around it, under output
    /// sample `x`.
    fn taps(x: usize) -> (usize, [f32; 3]) {
        let coarse = x / 2;
        if x.is_multiple_of(2) {
            (coarse, [0.125, 0.75, 0.125])
        } else {
            (coarse, [0.0, 0.5, 0.5])
        }
    }

    /// The horizontal pass of [`Self::expand`]: every row widened to `output_width`.
    fn expand_horizontal(strip: &StripF32, output_width: usize) -> Vec<f32> {
        let (coarse_width, height, channels) = (
            strip.width as usize,
            strip.rows as usize,
            strip.channels as usize,
        );
        let mut horizontal = vec![0.0f32; output_width * height * channels];
        if output_width > 0 {
            horizontal
                .par_chunks_mut(output_width * channels)
                .enumerate()
                .for_each(|(y, out)| {
                    let row = &strip.data[y * coarse_width * channels..][..coarse_width * channels];
                    for x in 0..output_width {
                        let (coarse, weights) = Self::taps(x);
                        for channel in 0..channels {
                            out[x * channels + channel] = (0..3)
                                .map(|tap| {
                                    weights[tap]
                                        * row[Self::clamp_index(
                                            coarse as isize + tap as isize - 1,
                                            coarse_width,
                                        ) * channels
                                            + channel]
                                })
                                .sum();
                        }
                    }
                });
        }
        horizontal
    }

    /// Interpolates a reduced strip back to `width` x `rows`: the inverse
    /// sampling of `reduce` (zero insertion followed by the same kernel, scaled by 4).
    pub fn expand(strip: &StripF32, width: u32, rows: u32) -> StripF32 {
        let (height, channels) = (strip.rows as usize, strip.channels as usize);
        let (output_width, output_height) = (width as usize, rows as usize);
        let horizontal = Self::expand_horizontal(strip, output_width);
        let mut data = vec![0.0f32; output_width * output_height * channels];
        if output_width > 0 {
            data.par_chunks_mut(output_width * channels)
                .enumerate()
                .for_each(|(y, out)| {
                    let (coarse, weights) = Self::taps(y);
                    for (column, output_value) in out.iter_mut().enumerate() {
                        *output_value = (0..3)
                            .map(|tap| {
                                weights[tap]
                                    * horizontal[Self::clamp_index(
                                        coarse as isize + tap as isize - 1,
                                        height,
                                    ) * output_width
                                        * channels
                                        + column]
                            })
                            .sum();
                    }
                });
        }
        StripF32 {
            y0: strip.y0 * 2,
            rows,
            width,
            channels: strip.channels,
            data,
        }
    }

    /// Laplacian pyramid with `levels` detail levels. For `y0` a multiple of
    /// `2^levels`, level `l` row `r` is row `y0 / 2^l + r` of the whole image's level.
    pub fn build(strip: &StripF32, levels: u32) -> LaplacianPyramid {
        let mut out = Vec::with_capacity(levels as usize + 1);
        let mut gauss = strip.clone();
        for _ in 0..levels {
            let next = Self::reduce(&gauss);
            let up = Self::expand(&next, gauss.width, gauss.rows);
            let mut detail = gauss;
            detail
                .data
                .par_iter_mut()
                .zip(&up.data)
                .for_each(|(gaussian, upsampled)| *gaussian -= upsampled);
            out.push(detail);
            gauss = next;
        }
        out.push(gauss);
        LaplacianPyramid { levels: out }
    }

    /// Rebuilds the strip from its pyramid; an error when the pyramid has no levels.
    pub fn collapse(&self) -> Result<StripF32> {
        let mut levels = self.levels.iter().rev();
        let mut current = levels
            .next()
            .ok_or_else(|| Error::Invalid("a pyramid has no base level".into()))?
            .clone();
        for detail in levels {
            let mut up = Self::expand(&current, detail.width, detail.rows);
            up.data
                .par_iter_mut()
                .zip(&detail.data)
                .for_each(|(upsampled, detail_level)| *upsampled += detail_level);
            up.y0 = detail.y0;
            current = up;
        }
        Ok(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fusion::strips::StripPlan;

    /// Builders of the strips the pyramid tests decompose.
    struct Strips;

    impl Strips {
        /// A strip of `width` by `rows` with `channels` channels of pseudo-random samples.
        fn image(width: u32, rows: u32, channels: u8) -> StripF32 {
            let count = (width * rows) as usize * channels as usize;
            let data = (0..count)
                .map(|index| {
                    let bits = (index as u32).wrapping_mul(2_654_435_761).rotate_left(11) >> 8;
                    bits as f32 / (1u32 << 24) as f32
                })
                .collect();
            StripF32::new(0, rows, width, channels, data).unwrap()
        }
    }

    /// Collapsing a pyramid rebuilds the image it was built from.
    #[test]
    fn laplacian_collapse_reconstructs_input() {
        for (width, height, levels) in [(67u32, 45u32, 4u32), (64, 64, 6), (5, 3, 3), (1, 9, 2)] {
            let image = Strips::image(width, height, 3);
            let pyramid = LaplacianPyramid::build(&image, levels);
            assert_eq!(pyramid.levels.len(), levels as usize + 1);
            // Level sizes halve, rounding up.
            for (level_index, level) in pyramid.levels.iter().enumerate() {
                assert_eq!(
                    level.width,
                    width.div_ceil(1 << level_index),
                    "{w}x{h} level {l}",
                    h = height,
                    l = level_index,
                    w = width
                );
                assert_eq!(level.rows, height.div_ceil(1 << level_index));
            }
            let back = pyramid.collapse().unwrap();
            assert_eq!((back.width, back.rows), (width, height));
            let worst = back
                .data
                .iter()
                .zip(&image.data)
                .map(|(built, expected)| (built - expected).abs())
                .fold(0.0, f32::max);
            assert!(
                worst < 1e-5,
                "{w}x{h} levels {levels}: error {worst}",
                h = height,
                w = width
            );
        }
        // The pyramid is not trivial: detail levels hold the high frequencies.
        let image = Strips::image(40, 40, 1);
        let pyramid = LaplacianPyramid::build(&image, 3);
        assert!(pyramid.levels[0].data.iter().any(|value| value.abs() > 0.1));
    }

    /// A pyramid without levels has no base to rebuild from and says so.
    #[test]
    fn a_pyramid_without_levels_is_an_error() {
        let empty = LaplacianPyramid { levels: Vec::new() };
        assert!(empty.collapse().is_err());
    }

    /// The pyramid of strips equals the same rows of the pyramid of the whole image.
    #[test]
    fn strip_pyramid_equals_whole_image_pyramid() {
        let (width, height, levels) = (70u32, 300u32, 3u32);
        let whole_image = Strips::image(width, height, 3);
        let whole = LaplacianPyramid::build(&whole_image, levels);
        let plan = StripPlan::new(64, 1 << levels, LaplacianPyramid::halo(levels));
        assert_eq!(plan.strip_rows % 8, 0);
        for span in plan.strips(height) {
            let stride = width as usize * 3;
            let part = StripF32::new(
                span.load_y0,
                span.load_rows,
                width,
                3,
                whole_image.data[span.load_y0 as usize * stride..]
                    [..span.load_rows as usize * stride]
                    .to_vec(),
            )
            .unwrap();
            assert_eq!(span.load_y0 % (1 << levels), 0);
            let pyramid = LaplacianPyramid::build(&part, levels);
            for (level_index, (got, want)) in pyramid.levels.iter().zip(&whole.levels).enumerate() {
                let scale = 1u32 << level_index;
                // Core rows of this level: the whole image's rows covered by the strip.
                let first = span.y0 / scale;
                let last = (span.y0 + span.rows).div_ceil(scale).min(want.rows);
                let stride = got.width as usize * 3;
                let off = (first - span.load_y0 / scale) as usize;
                let count = (last - first) as usize;
                assert_eq!(
                    got.data[off * stride..(off + count) * stride],
                    want.data[first as usize * stride..(first as usize + count) * stride],
                    "level {l}, strip at {}",
                    span.y0,
                    l = level_index
                );
            }
        }
    }
}
