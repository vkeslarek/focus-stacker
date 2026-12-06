//! Laplacian pyramids (Burt & Adelson 1983) of float strips.

use crate::image::StripF32;
use crate::{Error, Result};
use rayon::prelude::*;

/// The Laplacian levels `0 .. levels` and, last, the Gaussian base at level
/// `levels`. Level `l` has `ceil(n / 2^l)` samples along each axis.
#[derive(Clone, Debug, PartialEq)]
pub struct LaplacianPyramid {
    pub levels: Vec<StripF32>,
}

impl LaplacianPyramid {
    /// Rows above and below a strip that the coefficients of a `levels`-level
    /// pyramid read, as a multiple of `2^levels` (design.md "Strip equivalence").
    pub fn halo(levels: u32) -> u32 {
        1 << (levels + 2)
    }

    /// `i` clamped into `0..n`.
    fn clamp_index(i: isize, n: usize) -> usize {
        i.clamp(0, n as isize - 1) as usize
    }

    /// Smooths with the 5-tap binomial kernel and keeps every second sample of
    /// each axis, starting at the first. Edges repeat the border sample.
    pub fn reduce(s: &StripF32) -> StripF32 {
        let (w, h, ch) = (s.width as usize, s.rows as usize, s.channels as usize);
        let (ow, oh) = (w.div_ceil(2), h.div_ceil(2));
        const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
        // Horizontal pass on every row, decimating columns.
        let mut tmp = vec![0.0f32; ow * h * ch];
        if ow > 0 {
            tmp.par_chunks_mut(ow * ch)
                .enumerate()
                .for_each(|(y, out)| {
                    let row = &s.data[y * w * ch..][..w * ch];
                    for x in 0..ow {
                        for c in 0..ch {
                            out[x * ch + c] = (0..5)
                                .map(|t| {
                                    K[t] * row[Self::clamp_index(
                                        2 * x as isize + t as isize - 2,
                                        w,
                                    ) * ch
                                        + c]
                                })
                                .sum();
                        }
                    }
                });
        }
        // Vertical pass, decimating rows.
        let mut data = vec![0.0f32; ow * oh * ch];
        if ow > 0 {
            data.par_chunks_mut(ow * ch)
                .enumerate()
                .for_each(|(y, out)| {
                    for (i, o) in out.iter_mut().enumerate() {
                        *o = (0..5)
                            .map(|t| {
                                K[t] * tmp[Self::clamp_index(2 * y as isize + t as isize - 2, h)
                                    * ow
                                    * ch
                                    + i]
                            })
                            .sum();
                    }
                });
        }
        StripF32 {
            y0: s.y0 / 2,
            rows: oh as u32,
            width: ow as u32,
            channels: s.channels,
            data,
        }
    }

    /// Interpolates a reduced strip back to `width` x `rows`: the inverse
    /// sampling of `reduce` (zero insertion followed by the same kernel, scaled by 4).
    pub fn expand(s: &StripF32, width: u32, rows: u32) -> StripF32 {
        let (w, h, ch) = (s.width as usize, s.rows as usize, s.channels as usize);
        let (ow, oh) = (width as usize, rows as usize);
        // Weights of the coarse samples `i - 1, i, i + 1` under output sample `x`.
        let taps = |x: usize| -> (usize, [f32; 3]) {
            let i = x / 2;
            if x.is_multiple_of(2) {
                (i, [0.125, 0.75, 0.125])
            } else {
                (i, [0.0, 0.5, 0.5])
            }
        };
        let mut tmp = vec![0.0f32; ow * h * ch];
        if ow > 0 {
            tmp.par_chunks_mut(ow * ch)
                .enumerate()
                .for_each(|(y, out)| {
                    let row = &s.data[y * w * ch..][..w * ch];
                    for x in 0..ow {
                        let (i, k) = taps(x);
                        for c in 0..ch {
                            out[x * ch + c] = (0..3)
                                .map(|t| {
                                    k[t] * row
                                        [Self::clamp_index(i as isize + t as isize - 1, w) * ch + c]
                                })
                                .sum();
                        }
                    }
                });
        }
        let mut data = vec![0.0f32; ow * oh * ch];
        if ow > 0 {
            data.par_chunks_mut(ow * ch)
                .enumerate()
                .for_each(|(y, out)| {
                    let (i, k) = taps(y);
                    for (j, o) in out.iter_mut().enumerate() {
                        *o = (0..3)
                            .map(|t| {
                                k[t] * tmp[Self::clamp_index(i as isize + t as isize - 1, h)
                                    * ow
                                    * ch
                                    + j]
                            })
                            .sum();
                    }
                });
        }
        StripF32 {
            y0: s.y0 * 2,
            rows,
            width,
            channels: s.channels,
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
                .for_each(|(g, u)| *g -= u);
            out.push(detail);
            gauss = next;
        }
        out.push(gauss);
        LaplacianPyramid { levels: out }
    }

    /// Rebuilds the strip from its pyramid; an error when the pyramid has no levels.
    pub fn collapse(&self) -> Result<StripF32> {
        let mut levels = self.levels.iter().rev();
        let mut cur = levels
            .next()
            .ok_or_else(|| Error::Invalid("a pyramid has no base level".into()))?
            .clone();
        for detail in levels {
            let mut up = Self::expand(&cur, detail.width, detail.rows);
            up.data
                .par_iter_mut()
                .zip(&detail.data)
                .for_each(|(u, d)| *u += d);
            up.y0 = detail.y0;
            cur = up;
        }
        Ok(cur)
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
            let n = (width * rows) as usize * channels as usize;
            let data = (0..n)
                .map(|i| {
                    let v = (i as u32).wrapping_mul(2_654_435_761).rotate_left(11) >> 8;
                    v as f32 / (1u32 << 24) as f32
                })
                .collect();
            StripF32::new(0, rows, width, channels, data).unwrap()
        }
    }

    #[test]
    fn laplacian_collapse_reconstructs_input() {
        for (w, h, levels) in [(67u32, 45u32, 4u32), (64, 64, 6), (5, 3, 3), (1, 9, 2)] {
            let img = Strips::image(w, h, 3);
            let pyr = LaplacianPyramid::build(&img, levels);
            assert_eq!(pyr.levels.len(), levels as usize + 1);
            // Level sizes halve, rounding up.
            for (l, level) in pyr.levels.iter().enumerate() {
                assert_eq!(level.width, w.div_ceil(1 << l), "{w}x{h} level {l}");
                assert_eq!(level.rows, h.div_ceil(1 << l));
            }
            let back = pyr.collapse().unwrap();
            assert_eq!((back.width, back.rows), (w, h));
            let worst = back
                .data
                .iter()
                .zip(&img.data)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            assert!(worst < 1e-5, "{w}x{h} levels {levels}: error {worst}");
        }
        // The pyramid is not trivial: detail levels hold the high frequencies.
        let img = Strips::image(40, 40, 1);
        let pyr = LaplacianPyramid::build(&img, 3);
        assert!(pyr.levels[0].data.iter().any(|v| v.abs() > 0.1));
    }

    /// A pyramid without levels has no base to rebuild from and says so.
    #[test]
    fn a_pyramid_without_levels_is_an_error() {
        let empty = LaplacianPyramid { levels: Vec::new() };
        assert!(empty.collapse().is_err());
    }

    #[test]
    fn strip_pyramid_equals_whole_image_pyramid() {
        let (w, h, levels) = (70u32, 300u32, 3u32);
        let whole_img = Strips::image(w, h, 3);
        let whole = LaplacianPyramid::build(&whole_img, levels);
        let plan = StripPlan::new(64, 1 << levels, LaplacianPyramid::halo(levels));
        assert_eq!(plan.strip_rows % 8, 0);
        for span in plan.strips(h) {
            let stride = w as usize * 3;
            let part = StripF32::new(
                span.load_y0,
                span.load_rows,
                w,
                3,
                whole_img.data[span.load_y0 as usize * stride..]
                    [..span.load_rows as usize * stride]
                    .to_vec(),
            )
            .unwrap();
            assert_eq!(span.load_y0 % (1 << levels), 0);
            let pyr = LaplacianPyramid::build(&part, levels);
            for (l, (got, want)) in pyr.levels.iter().zip(&whole.levels).enumerate() {
                let scale = 1u32 << l;
                // Core rows of this level: the whole image's rows covered by the strip.
                let first = span.y0 / scale;
                let last = (span.y0 + span.rows).div_ceil(scale).min(want.rows);
                let stride = got.width as usize * 3;
                let off = (first - span.load_y0 / scale) as usize;
                let n = (last - first) as usize;
                assert_eq!(
                    got.data[off * stride..(off + n) * stride],
                    want.data[first as usize * stride..(first as usize + n) * stride],
                    "level {l}, strip at {}",
                    span.y0
                );
            }
        }
    }
}
