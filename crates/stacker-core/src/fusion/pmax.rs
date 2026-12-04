//! PMax-style pyramid fusion: at every level of a Laplacian pyramid each pixel
//! takes the coefficients of the frame that is locally the most active.

use super::pyramid::{LaplacianPyramid, build_laplacian, collapse, pyramid_halo, reduce};
use super::strips::{AlignedFrames, FusionMethod, StripPlan, StripSpan};
use crate::filter::box_sum;
use crate::image::{Plane, Rgb16, Size, StripF32, f32_to_u16, luma};
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::{Error, Result};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PyramidParams {
    /// Laplacian levels (the Gaussian base comes on top of them).
    pub levels: u32,
    /// Side of the square window that sums the coefficient magnitudes: 3, 5 or 7.
    pub activity_window: u32,
}

impl Default for PyramidParams {
    fn default() -> Self {
        Self {
            levels: 6,
            activity_window: 3,
        }
    }
}

/// Rows per strip unless a test asks for another size.
pub const STRIP_ROWS: u32 = 512;

/// Activity within this share of the stored maximum counts as a tie: the
/// coefficients are blended instead of switched.
const TIE: f32 = 0.1;

pub struct Pyramid {
    pub params: PyramidParams,
    pub strip_rows: u32,
}

impl Default for Pyramid {
    fn default() -> Self {
        Self::new(PyramidParams::default())
    }
}

/// Whole-image state of one detail level.
struct Level {
    width: usize,
    height: usize,
    coef: Vec<f32>,
    activity: Vec<f32>,
}

impl Pyramid {
    pub fn new(params: PyramidParams) -> Self {
        Self {
            params,
            strip_rows: STRIP_ROWS,
        }
    }

    /// Rows a strip needs beyond its own for every output coefficient to match
    /// the whole-image pyramid: the pyramid's reach plus the activity window
    /// at the coarsest detail level.
    fn halo(&self) -> u32 {
        let reach = (self.params.activity_window / 2).max(1);
        pyramid_halo(self.params.levels) + (reach << self.params.levels)
    }
}

/// Folds one frame's coefficients into the stored ones at the rows of `span`.
fn update_level(
    level: &mut Level,
    coef: &StripF32,
    activity: &[f32],
    first_row: usize,
    rows: usize,
    offset: usize,
    first_frame: bool,
) {
    let w = level.width;
    level.coef[first_row * w * 3..(first_row + rows) * w * 3]
        .par_chunks_mut(w * 3)
        .zip(level.activity[first_row * w..(first_row + rows) * w].par_chunks_mut(w))
        .enumerate()
        .for_each(|(r, (crow, arow))| {
            let src = &coef.data[(offset + r) * w * 3..][..w * 3];
            let act = &activity[(offset + r) * w..][..w];
            for x in 0..w {
                let (a, m) = (act[x], arow[x]);
                // Weight of the new frame: 1 above the tie band, 0 below it.
                let t = if first_frame {
                    1.0
                } else if m > 0.0 {
                    ((a / m - (1.0 - TIE)) / (2.0 * TIE)).clamp(0.0, 1.0)
                } else if a > 0.0 {
                    1.0
                } else {
                    0.5
                };
                if t > 0.0 {
                    for c in 0..3 {
                        crow[x * 3 + c] += t * (src[x * 3 + c] - crow[x * 3 + c]);
                    }
                }
                arow[x] = m.max(a);
            }
        });
}

/// Sum of |luma of the coefficient| over a `window` x `window` square.
fn activity(coef: &StripF32, window: u32) -> Plane {
    let data = coef
        .data
        .par_chunks(3)
        .map(|p| luma([p[0], p[1], p[2]]).abs())
        .collect();
    let magnitude = Plane {
        width: coef.width,
        height: coef.rows,
        data,
    };
    box_sum(&magnitude, window / 2)
}

impl FusionMethod for Pyramid {
    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Rgb16> {
        let n = frames.len();
        if n == 0 {
            return Err(Error::Invalid("no frames to fuse".into()));
        }
        let levels = self.params.levels.max(1);
        let (w, h) = (size.width as usize, size.height as usize);
        let dims = |l: u32| (w.div_ceil(1 << l), h.div_ceil(1 << l));
        let mut detail: Vec<Level> = (0..levels)
            .map(|l| {
                let (lw, lh) = dims(l);
                Level {
                    width: lw,
                    height: lh,
                    coef: vec![0.0; lw * lh * 3],
                    activity: vec![0.0; lw * lh],
                }
            })
            .collect();
        let (bw, bh) = dims(levels);
        let mut base = vec![0.0f32; bw * bh * 3];
        let mut base_weight = vec![0.0f32; bw * bh];
        // Per-pixel min and max over the frames, as 16-bit codes.
        let mut lo = vec![u16::MAX; w * h * 3];
        let mut hi = vec![0u16; w * h * 3];

        let plan = StripPlan::new(self.strip_rows, 1 << levels, self.halo());
        for k in 0..n {
            let frame = frames.open(k)?;
            let spans: Vec<_> = plan.strips(size.height).collect();
            for (i, &span) in spans.iter().enumerate() {
                cancel.check()?;
                let strip = frame.strip(span);
                // The next strip resamples while this one is folded.
                if let Some(&next) = spans.get(i + 1) {
                    frame.prefetch(next);
                }
                self.fold_strip(
                    &strip,
                    span,
                    levels,
                    k == 0,
                    &mut detail,
                    (&mut base, &mut base_weight, bw),
                    (&mut lo, &mut hi, w),
                );
            }
            sink.send(Progress::new(k + 1, n));
        }

        // Base: activity-weighted mean.
        for (b, wt) in base.chunks_mut(3).zip(&base_weight) {
            b.iter_mut().for_each(|v| *v /= wt);
        }
        let mut pyramid = LaplacianPyramid {
            levels: detail
                .into_iter()
                .map(|l| StripF32 {
                    y0: 0,
                    rows: l.height as u32,
                    width: l.width as u32,
                    channels: 3,
                    data: l.coef,
                })
                .collect(),
        };
        pyramid.levels.push(StripF32 {
            y0: 0,
            rows: bh as u32,
            width: bw as u32,
            channels: 3,
            data: base,
        });
        let fused = collapse(&pyramid);
        let data = fused
            .data
            .par_iter()
            .zip(lo.par_iter().zip(&hi))
            .map(|(&v, (&l, &h))| {
                let code = f32_to_u16(v);
                code.clamp(l, h)
            })
            .collect();
        Rgb16::new(size.width, size.height, data)
    }
}

impl Pyramid {
    #[allow(clippy::too_many_arguments)]
    fn fold_strip(
        &self,
        strip: &StripF32,
        span: StripSpan,
        levels: u32,
        first_frame: bool,
        detail: &mut [Level],
        (base, base_weight, bw): (&mut [f32], &mut [f32], usize),
        (lo, hi, w): (&mut [u16], &mut [u16], usize),
    ) {
        // The range of the inputs at the core rows.
        let off = span.core_offset() as usize;
        let (first, rows) = (span.y0 as usize, span.rows as usize);
        let core = &strip.data[off * w * 3..(off + rows) * w * 3];
        lo[first * w * 3..(first + rows) * w * 3]
            .par_iter_mut()
            .zip(hi[first * w * 3..(first + rows) * w * 3].par_iter_mut())
            .zip(core)
            .for_each(|((l, h), &v)| {
                let x = v * 65535.0;
                *l = (*l).min((x + 1e-3).floor().clamp(0.0, 65535.0) as u16);
                *h = (*h).max((x - 1e-3).ceil().clamp(0.0, 65535.0) as u16);
            });

        let pyramid = build_laplacian(strip, levels);
        let top_level = detail.len() - 1;
        let mut last_activity = None;
        for (l, level) in detail.iter_mut().enumerate() {
            let scale = 1usize << l;
            let coef = &pyramid.levels[l];
            let act = activity(coef, self.params.activity_window);
            let top = (span.y0 as usize) / scale;
            let bottom = ((span.y0 + span.rows) as usize)
                .div_ceil(scale)
                .min(level.height);
            let offset = top - (span.load_y0 as usize) / scale;
            update_level(
                level,
                coef,
                &act.data,
                top,
                bottom - top,
                offset,
                first_frame,
            );
            if l == top_level {
                last_activity = Some(act);
            }
        }
        // Base level, weighted by the coarsest detail activity brought down to its grid.
        let act = last_activity.expect("at least one level");
        let weight = reduce(&StripF32 {
            y0: 0,
            rows: act.height,
            width: act.width,
            channels: 1,
            data: act.data,
        });
        let b = &pyramid.levels[levels as usize];
        let scale = 1usize << levels;
        let top = (span.y0 as usize) / scale;
        let bh = base.len() / 3 / bw;
        let bottom = ((span.y0 + span.rows) as usize).div_ceil(scale).min(bh);
        let offset = top - (span.load_y0 as usize) / scale;
        for r in 0..bottom - top {
            for x in 0..bw {
                let wt = weight.data[(offset + r) * bw + x] + 1e-9;
                let at = (top + r) * bw + x;
                base_weight[at] += wt;
                for c in 0..3 {
                    base[at * 3 + c] += wt * b.data[((offset + r) * bw + x) * 3 + c];
                }
            }
        }
    }
}
