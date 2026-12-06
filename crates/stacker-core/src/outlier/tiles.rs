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
    /// The largest even size up to `minimum` with no prime factor above 5. OpenCV's
    /// phase correlation reads the peak half a pixel off at any other size
    /// (odd, or padded to an odd transform size).
    fn fft_friendly(minimum: usize) -> usize {
        let smooth = |mut candidate: usize| {
            for factor in [2, 3, 5] {
                while candidate.is_multiple_of(factor) {
                    candidate /= factor;
                }
            }
            candidate == 1
        };
        (2..=minimum)
            .rev()
            .find(|&candidate| candidate.is_multiple_of(2) && smooth(candidate))
            .unwrap_or(2)
    }

    /// The tile of `plane` whose top-left pixel is `(x0, y0)` and whose size is `width` by
    /// `height`.
    fn crop(plane: &Plane, x0: usize, y0: usize, width: usize, height: usize) -> Plane {
        let mut data = Vec::with_capacity(width * height);
        for y in y0..y0 + height {
            let row = y * plane.width as usize + x0;
            data.extend_from_slice(&plane.data[row..row + width]);
        }
        Plane {
            width: width as u32,
            height: height as u32,
            data,
        }
    }

    /// Mean squared central-difference gradient; NaN when the tile has a NaN.
    fn gradient_energy(tile: &Plane) -> f32 {
        let (width, height) = (tile.width as usize, tile.height as usize);
        if tile.data.iter().any(|value| !value.is_finite()) {
            return f32::NAN;
        }
        let mut sum = 0.0f64;
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let gradient_x =
                    (tile.data[y * width + x + 1] - tile.data[y * width + x - 1]) * 0.5;
                let gradient_y =
                    (tile.data[(y + 1) * width + x] - tile.data[(y - 1) * width + x]) * 0.5;
                sum += (gradient_x * gradient_x + gradient_y * gradient_y) as f64;
            }
        }
        (sum / ((width - 2) * (height - 2)) as f64) as f32
    }

    /// Residual of one tile in pixels; `None` when either side has no texture or the correlation
    /// peak is unreliable.
    fn residual(reference: &Plane, target: &Plane, window: &Mat) -> Result<Option<(f64, f64)>> {
        let valid = |energy: f32| energy.is_finite() && energy > TILE_TEXTURE_FLOOR;
        if !valid(Self::gradient_energy(reference)) || !valid(Self::gradient_energy(target)) {
            return Ok(None);
        }
        let mut response = 0.0f64;
        let shift = phase_correlate(
            &reference.as_mat()?,
            &target.as_mat()?,
            window,
            Some(&mut response),
        )?;
        // A low response is a false peak (defocus flips the phase), not a shift.
        if response < TILE_RESPONSE_MINIMUM {
            return Ok(None);
        }
        Ok(Some((shift.x, shift.y)))
    }

    /// The root of the group `index` belongs to in `parent`, flattening the path on the way.
    fn find_root(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }

    /// Size of the largest group of 8-connected grid tiles whose displacement
    /// vectors agree with their neighbours' (`|a - b| <= max(3 px, 0.25 |a|)`).
    /// A moved object makes one coherent blob; false correlation peaks point in
    /// random directions and stay in small groups.
    fn largest_coherent_cluster(tiles: &[Shift]) -> usize {
        let count = tiles.len();
        let mut parent: Vec<usize> = (0..count).collect();
        let at: HashMap<(usize, usize), usize> = tiles
            .iter()
            .enumerate()
            .map(|(index, tile)| (tile.0, index))
            .collect();
        for (index, &((column, row), vector_first)) in tiles.iter().enumerate() {
            for (step_column, step_row) in [(1i64, -1i64), (1, 0), (1, 1), (0, 1)] {
                let (neighbour_column, neighbour_row) =
                    (column as i64 + step_column, row as i64 + step_row);
                if neighbour_column < 0 || neighbour_row < 0 {
                    continue;
                }
                if let Some(&neighbour) =
                    at.get(&(neighbour_column as usize, neighbour_row as usize))
                {
                    let vector_second = tiles[neighbour].1;
                    let difference =
                        (vector_first.0 - vector_second.0).hypot(vector_first.1 - vector_second.1);
                    let tolerance = (0.25 * vector_first.0.hypot(vector_first.1))
                        .max(0.25 * vector_second.0.hypot(vector_second.1))
                        .max(3.0);
                    if difference <= tolerance {
                        let (root_first, root_second) = (
                            Self::find_root(&mut parent, index),
                            Self::find_root(&mut parent, neighbour),
                        );
                        parent[root_first] = root_second;
                    }
                }
            }
        }
        let mut sizes: HashMap<usize, usize> = HashMap::new();
        for index in 0..count {
            *sizes
                .entry(Self::find_root(&mut parent, index))
                .or_default() += 1;
        }
        sizes.into_values().max().unwrap_or(0)
    }

    /// The median of `values`, which this sorts.
    fn median(values: &mut [f64]) -> f64 {
        values.sort_by(|first, second| first.total_cmp(second));
        let count = values.len();
        if count % 2 == 1 {
            values[count / 2]
        } else {
            (values[count / 2 - 1] + values[count / 2]) / 2.0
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
            .map(|row| (row, row * step_y))
            .take_while(|&(_, y)| y + tile_height <= height)
            .flat_map(|(row, y)| {
                (0..)
                    .map(|column| (column, column * step_x))
                    .take_while(move |&(_, x)| x + tile_width <= width)
                    .map(move |(column, x)| ((column, row), (x, y)))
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
                .map(|shift| (cell, shift)))
            })
            .collect::<Result<_>>()?;
        Ok(residuals.into_iter().flatten().collect())
    }

    /// The three metric rows of the measured `tiles`.
    fn rows(tiles: &[Shift]) -> Vec<MetricValue> {
        let mut measured: Vec<f64> = tiles.iter().map(|tile| tile.1.0.hypot(tile.1.1)).collect();
        let count = measured.len() as f64;
        let large: Vec<Shift> = tiles
            .iter()
            .copied()
            .filter(|tile| tile.1.0.hypot(tile.1.1) > TILE_RESIDUAL_LIMIT)
            .collect();
        let fraction = large.len() as f64 / count;
        let cluster = Self::largest_coherent_cluster(&large) as f64 / count;
        let median = Self::median(&mut measured);
        vec![
            MetricValue {
                metric: Metric::TileMedianResidual,
                value: median as f32,
                level: Level::above(median, TILE_MEDIAN_SUSPECT, TILE_MEDIAN_EXCLUDE),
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
    pub fn of(reference: &'a Plane, target_aligned: &'a Plane) -> Result<Vec<MetricValue>> {
        let pair = TileResiduals {
            reference,
            aligned: target_aligned,
        };
        let (width, height) = (reference.width as usize, reference.height as usize);
        let (cell_width, cell_height) = (width / GRID.0 as usize, height / GRID.1 as usize);
        let (tile_width, tile_height) = (
            Self::fft_friendly(cell_width),
            Self::fft_friendly(cell_height),
        );
        if tile_width < 8
            || tile_height < 8
            || target_aligned.width != reference.width
            || target_aligned.height != reference.height
        {
            return Ok(Vec::new());
        }
        let mut window = Mat::default();
        create_hanning_window(
            &mut window,
            CvSize::new(tile_width as i32, tile_height as i32),
            CV_32F,
        )?;
        let (step_x, step_y) = ((cell_width / 2).max(1), (cell_height / 2).max(1));
        // (column, row) on the tile grid and the pixel origin of each tile.
        let origins = Self::origins((width, height), (tile_width, tile_height), (step_x, step_y));
        let tiles = pair.measure_tiles(&origins, (tile_width, tile_height), &window)?;
        if tiles.is_empty() {
            return Ok(Vec::new());
        }
        Ok(Self::rows(&tiles))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of tiles that moved the same way counts as one cluster, and scattered vectors do
    /// not.
    #[test]
    fn coherent_block_is_counted_and_scattered_vectors_are_not() {
        let block: Vec<_> = (0..4)
            .flat_map(|row| (0..3).map(move |column| ((column, row), (12.0, 0.5))))
            .collect();
        assert_eq!(TileResiduals::largest_coherent_cluster(&block), 12);
        // Same positions, vectors of 30 to 80 px pointing every which way.
        let scattered: Vec<_> = block
            .iter()
            .enumerate()
            .map(|(index, &(cell, _))| {
                let angle = index as f64 * 2.4;
                let length = 30.0 + (index * 7 % 50) as f64;
                (cell, (length * angle.cos(), length * angle.sin()))
            })
            .collect();
        assert!(TileResiduals::largest_coherent_cluster(&scattered) <= 3);
        assert_eq!(TileResiduals::largest_coherent_cluster(&[]), 0);
    }
}
