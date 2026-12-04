//! Residual displacement per tile: after alignment, content that still moves
//! by more than a fraction of a pixel is a local outlier (a moving subject,
//! a frame with a displaced region).
//!
//! `b_aligned` is `b` resampled into the coordinates of `a`; samples outside
//! `b` are NaN and a tile that touches one is not measured.

use super::limits::*;
use super::{Level, Metric, MetricValue};
use crate::Result;
use crate::cv::plane_as_mat;
use crate::image::Plane;
use opencv::core::{CV_32F, Mat, Size as CvSize};
use opencv::imgproc::{create_hanning_window, phase_correlate};
use rayon::prelude::*;

/// Grid of cells over the plane; a tile is about one cell, tiles advance by half a cell.
const GRID: (u32, u32) = (16, 12);

/// The largest even size up to `n` with no prime factor above 5. OpenCV's
/// phase correlation reads the peak half a pixel off at any other size
/// (odd, or padded to an odd transform size).
fn fft_friendly(n: usize) -> usize {
    let smooth = |mut m: usize| {
        for f in [2, 3, 5] {
            while m.is_multiple_of(f) {
                m /= f;
            }
        }
        m == 1
    };
    (2..=n)
        .rev()
        .find(|&m| m.is_multiple_of(2) && smooth(m))
        .unwrap_or(2)
}

fn crop(p: &Plane, x0: usize, y0: usize, w: usize, h: usize) -> Plane {
    let mut data = Vec::with_capacity(w * h);
    for y in y0..y0 + h {
        let row = y * p.width as usize + x0;
        data.extend_from_slice(&p.data[row..row + w]);
    }
    Plane {
        width: w as u32,
        height: h as u32,
        data,
    }
}

/// Mean squared central-difference gradient; NaN when the tile has a NaN.
fn gradient_energy(t: &Plane) -> f32 {
    let (w, h) = (t.width as usize, t.height as usize);
    if t.data.iter().any(|v| !v.is_finite()) {
        return f32::NAN;
    }
    let mut sum = 0.0f64;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let gx = (t.data[y * w + x + 1] - t.data[y * w + x - 1]) * 0.5;
            let gy = (t.data[(y + 1) * w + x] - t.data[(y - 1) * w + x]) * 0.5;
            sum += (gx * gx + gy * gy) as f64;
        }
    }
    (sum / ((w - 2) * (h - 2)) as f64) as f32
}

/// Residual of one tile in pixels; `None` when either side has no texture.
fn residual(a: &Plane, b: &Plane, window: &Mat) -> Result<Option<f64>> {
    let valid = |e: f32| e.is_finite() && e > TILE_TEXTURE_FLOOR;
    if !valid(gradient_energy(a)) || !valid(gradient_energy(b)) {
        return Ok(None);
    }
    let shift = phase_correlate(&plane_as_mat(a)?, &plane_as_mat(b)?, window, None)?;
    Ok(Some(shift.x.hypot(shift.y)))
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn above(v: f64, suspect: f64, exclude: f64) -> Level {
    if v > exclude {
        Level::Exclude
    } else if v > suspect {
        Level::Suspect
    } else {
        Level::Ok
    }
}

/// Median residual over the measured tiles and the fraction of them above
/// the residual limit; empty when no tile has texture in both planes.
pub fn tile_residuals(a: &Plane, b_aligned: &Plane) -> Result<Vec<MetricValue>> {
    let (w, h) = (a.width as usize, a.height as usize);
    let (cw, ch) = (w / GRID.0 as usize, h / GRID.1 as usize);
    let (tw, th) = (fft_friendly(cw), fft_friendly(ch));
    if tw < 8 || th < 8 || b_aligned.width != a.width || b_aligned.height != a.height {
        return Ok(Vec::new());
    }
    let mut window = Mat::default();
    create_hanning_window(&mut window, CvSize::new(tw as i32, th as i32), CV_32F)?;
    let (sx, sy) = ((cw / 2).max(1), (ch / 2).max(1));
    let origins: Vec<(usize, usize)> = (0..)
        .map(|j| j * sy)
        .take_while(|y| y + th <= h)
        .flat_map(|y| {
            (0..)
                .map(|i| i * sx)
                .take_while(move |x| x + tw <= w)
                .map(move |x| (x, y))
        })
        .collect();
    let residuals: Vec<Option<f64>> = origins
        .par_iter()
        .map(|&(x, y)| {
            residual(
                &crop(a, x, y, tw, th),
                &crop(b_aligned, x, y, tw, th),
                &window,
            )
        })
        .collect::<Result<_>>()?;
    let mut measured: Vec<f64> = residuals.into_iter().flatten().collect();
    if measured.is_empty() {
        return Ok(Vec::new());
    }
    let fraction = measured
        .iter()
        .filter(|&&r| r > TILE_RESIDUAL_LIMIT)
        .count() as f64
        / measured.len() as f64;
    let med = median(&mut measured);
    Ok(vec![
        MetricValue {
            metric: Metric::TileMedianResidual,
            value: med as f32,
            level: above(med, TILE_MEDIAN_SUSPECT, TILE_MEDIAN_EXCLUDE),
        },
        MetricValue {
            metric: Metric::TileOutlierFraction,
            value: fraction as f32,
            level: above(fraction, TILE_FRACTION_SUSPECT, TILE_FRACTION_EXCLUDE),
        },
    ])
}
