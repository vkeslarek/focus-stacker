//! Residual displacement per tile: after alignment, content that still moves
//! by more than a fraction of a pixel is a local outlier (a moving subject,
//! a frame with a displaced region).
//!
//! `b_aligned` is `b` resampled into the coordinates of `a`; samples outside
//! `b` are NaN and a tile that touches one is not measured.

use super::limits::*;
use super::{Level, Metric, MetricValue};
use crate::Result;
use crate::image::Plane;
use opencv::core::{CV_32F, Mat, Size as CvSize};
use opencv::imgproc::{create_hanning_window, phase_correlate};
use rayon::prelude::*;
use std::collections::HashMap;

/// Grid of cells over the plane; a tile is about one cell, tiles advance by half a cell.
const GRID: (u32, u32) = (16, 12);

/// A measured tile: its (column, row) on the tile grid and its shift in pixels.
type Shift = ((usize, usize), (f64, f64));

/// A tile's (column, row) on the tile grid and the (x, y) pixel origin of the tile.
type Origin = ((usize, usize), (usize, usize));

/// The residual displacement of the tiles of one aligned pair.
pub struct TileResiduals<'a> {
    /// The plane the pair is measured against.
    reference: &'a Plane,
    /// The other plane, resampled into the coordinates of `reference`.
    aligned: &'a Plane,
}

impl<'a> TileResiduals<'a> {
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

    /// The tile of `p` whose top-left pixel is `(x0, y0)` and whose size is `w` by `h`.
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

    /// Residual of one tile in pixels; `None` when either side has no texture or the correlation peak is unreliable.
    fn residual(a: &Plane, b: &Plane, window: &Mat) -> Result<Option<(f64, f64)>> {
        let valid = |e: f32| e.is_finite() && e > TILE_TEXTURE_FLOOR;
        if !valid(Self::gradient_energy(a)) || !valid(Self::gradient_energy(b)) {
            return Ok(None);
        }
        let mut response = 0.0f64;
        let shift = phase_correlate(&a.as_mat()?, &b.as_mat()?, window, Some(&mut response))?;
        // A low response is a false peak (defocus flips the phase), not a shift.
        if response < TILE_RESPONSE_MIN {
            return Ok(None);
        }
        Ok(Some((shift.x, shift.y)))
    }

    /// The root of the group `i` belongs to in `parent`, flattening the path on the way.
    fn find_root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }

    /// Size of the largest group of 8-connected grid tiles whose displacement
    /// vectors agree with their neighbours' (`|a - b| <= max(3 px, 0.25 |a|)`).
    /// A moved object makes one coherent blob; false correlation peaks point in
    /// random directions and stay in small groups.
    fn largest_coherent_cluster(tiles: &[Shift]) -> usize {
        let n = tiles.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let at: HashMap<(usize, usize), usize> =
            tiles.iter().enumerate().map(|(k, t)| (t.0, k)).collect();
        for (k, &((i, j), va)) in tiles.iter().enumerate() {
            for (di, dj) in [(1i64, -1i64), (1, 0), (1, 1), (0, 1)] {
                let (ni, nj) = (i as i64 + di, j as i64 + dj);
                if ni < 0 || nj < 0 {
                    continue;
                }
                if let Some(&m) = at.get(&(ni as usize, nj as usize)) {
                    let vb = tiles[m].1;
                    let diff = (va.0 - vb.0).hypot(va.1 - vb.1);
                    let tol = (0.25 * va.0.hypot(va.1))
                        .max(0.25 * vb.0.hypot(vb.1))
                        .max(3.0);
                    if diff <= tol {
                        let (ra, rb) = (
                            Self::find_root(&mut parent, k),
                            Self::find_root(&mut parent, m),
                        );
                        parent[ra] = rb;
                    }
                }
            }
        }
        let mut sizes: HashMap<usize, usize> = HashMap::new();
        for k in 0..n {
            *sizes.entry(Self::find_root(&mut parent, k)).or_default() += 1;
        }
        sizes.into_values().max().unwrap_or(0)
    }

    /// The median of `v`, which this sorts.
    fn median(v: &mut [f64]) -> f64 {
        v.sort_by(|a, b| a.total_cmp(b));
        let n = v.len();
        if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        }
    }

    /// The (column, row) on the tile grid and the pixel origin of every tile of
    /// a plane of `width` by `height`, for tiles of `tile_width` by `tile_height`
    /// that advance by `step_x` and `step_y`.
    fn origins(
        (width, height): (usize, usize),
        (tile_width, tile_height): (usize, usize),
        (step_x, step_y): (usize, usize),
    ) -> Vec<Origin> {
        (0..)
            .map(|j| (j, j * step_y))
            .take_while(|&(_, y)| y + tile_height <= height)
            .flat_map(|(j, y)| {
                (0..)
                    .map(|i| (i, i * step_x))
                    .take_while(move |&(_, x)| x + tile_width <= width)
                    .map(move |(i, x)| ((i, j), (x, y)))
            })
            .collect()
    }

    /// The residual of every tile at `origins` that can be measured, in parallel.
    fn measure_tiles(
        &self,
        origins: &[Origin],
        (tile_width, tile_height): (usize, usize),
        window: &Mat,
    ) -> Result<Vec<Shift>> {
        let residuals: Vec<Option<Shift>> = origins
            .par_iter()
            .map(|&(cell, (x, y))| {
                Ok(Self::residual(
                    &Self::crop(self.reference, x, y, tile_width, tile_height),
                    &Self::crop(self.aligned, x, y, tile_width, tile_height),
                    window,
                )?
                .map(|v| (cell, v)))
            })
            .collect::<Result<_>>()?;
        Ok(residuals.into_iter().flatten().collect())
    }

    /// The three metric rows of the measured `tiles`.
    fn rows(tiles: &[Shift]) -> Vec<MetricValue> {
        let mut measured: Vec<f64> = tiles.iter().map(|t| t.1.0.hypot(t.1.1)).collect();
        let n = measured.len() as f64;
        let large: Vec<Shift> = tiles
            .iter()
            .copied()
            .filter(|t| t.1.0.hypot(t.1.1) > TILE_RESIDUAL_LIMIT)
            .collect();
        let fraction = large.len() as f64 / n;
        let cluster = Self::largest_coherent_cluster(&large) as f64 / n;
        let med = Self::median(&mut measured);
        vec![
            MetricValue {
                metric: Metric::TileMedianResidual,
                value: med as f32,
                level: Level::above(med, TILE_MEDIAN_SUSPECT, TILE_MEDIAN_EXCLUDE),
            },
            MetricValue {
                metric: Metric::TileOutlierFraction,
                value: fraction as f32,
                level: Level::above(fraction, TILE_FRACTION_SUSPECT, f64::INFINITY),
            },
            MetricValue {
                metric: Metric::TileCoherentCluster,
                value: cluster as f32,
                level: Level::above(cluster, TILE_CLUSTER_SUSPECT, TILE_CLUSTER_EXCLUDE),
            },
        ]
    }

    /// Median residual over the measured tiles and the fraction of them above
    /// the residual limit; empty when no tile has texture in both planes.
    pub fn of(a: &'a Plane, b_aligned: &'a Plane) -> Result<Vec<MetricValue>> {
        let pair = TileResiduals {
            reference: a,
            aligned: b_aligned,
        };
        let (w, h) = (a.width as usize, a.height as usize);
        let (cw, ch) = (w / GRID.0 as usize, h / GRID.1 as usize);
        let (tw, th) = (Self::fft_friendly(cw), Self::fft_friendly(ch));
        if tw < 8 || th < 8 || b_aligned.width != a.width || b_aligned.height != a.height {
            return Ok(Vec::new());
        }
        let mut window = Mat::default();
        create_hanning_window(&mut window, CvSize::new(tw as i32, th as i32), CV_32F)?;
        let (sx, sy) = ((cw / 2).max(1), (ch / 2).max(1));
        // (column, row) on the tile grid and the pixel origin of each tile.
        let origins = Self::origins((w, h), (tw, th), (sx, sy));
        let tiles = pair.measure_tiles(&origins, (tw, th), &window)?;
        if tiles.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Self::rows(&tiles))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coherent_block_is_counted_and_scattered_vectors_are_not() {
        let block: Vec<_> = (0..4)
            .flat_map(|j| (0..3).map(move |i| ((i, j), (12.0, 0.5))))
            .collect();
        assert_eq!(TileResiduals::largest_coherent_cluster(&block), 12);
        // Same positions, vectors of 30 to 80 px pointing every which way.
        let scattered: Vec<_> = block
            .iter()
            .enumerate()
            .map(|(k, &(c, _))| {
                let ang = k as f64 * 2.4;
                let len = 30.0 + (k * 7 % 50) as f64;
                (c, (len * ang.cos(), len * ang.sin()))
            })
            .collect();
        assert!(TileResiduals::largest_coherent_cluster(&scattered) <= 3);
        assert_eq!(TileResiduals::largest_coherent_cluster(&[]), 0);
    }
}
