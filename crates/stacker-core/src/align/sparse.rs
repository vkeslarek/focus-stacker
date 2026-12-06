//! Sparse direct refinement: the ECC criterion (zero-mean normalised
//! correlation) over a few pixels per grid cell, maximised by Gauss-Newton on
//! the parameters of the model (design.md "Amendment 2026-12-04").
//!
//! Dense ECC at full resolution costs about 0.55 s per iteration and is
//! memory-bound. The same optimum is reached from the pixels with the largest
//! gradient, which carry all the information about the registration. They are
//! picked per cell of a grid over the whole reference plane, so scale and
//! rotation see the borders (a central window failed with 0.8-3.5 px error).

use super::model::{Model, Point, Transform};
use super::refine::EccRefiner;
use crate::image::Plane;
use crate::stack::settings::AlignParameters;
use crate::{Error, Result};
use rayon::prelude::*;

/// Mean gradient magnitude below which a pixel has no texture to register
/// (planes hold values in 0..=1).
const TEXTURE_FLOOR: f32 = 2e-3;
/// Samples of the final correlation: every `EVALUATION_STRIDE`-th pixel in both
/// directions, which makes the value comparable to the whole-image ECC one.
const EVALUATION_STRIDE: usize = 8;
/// Fixed reduction chunk: the sums do not depend on the thread count.
const CHUNK: usize = 8192;
/// Most parameters of any model (perspective).
const MAXIMUM_PARAMETERS: usize = 8;
/// Fewest samples per parameter below which the solve is refused.
const MINIMUM_SAMPLES_PER_PARAMETER: usize = 50;

/// One sample of the reference plane: normalised coordinates and its value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sample {
    offset_x: f32,
    offset_y: f32,
    reference_value: f32,
}

/// The samples taken from the reference plane.
pub(crate) struct Samples {
    /// The samples, from every grid cell.
    pub samples: Vec<Sample>,
    /// Samples taken in each grid cell, row-major.
    pub per_cell: Vec<usize>,
}

/// Normalisation of pixel coordinates: centred on the plane, scaled so the
/// parameters are of order one whatever the resolution.
#[derive(Clone, Copy)]
struct Frame {
    centre_x: f64,
    centre_y: f64,
    scale: f64,
}

impl Frame {
    /// The normalisation of `plane` at `scale`: centred on the plane.
    fn of(plane: &Plane, scale: f64) -> Self {
        Self {
            centre_x: (plane.width as f64 - 1.0) / 2.0,
            centre_y: (plane.height as f64 - 1.0) / 2.0,
            scale,
        }
    }

    /// Pixel index coordinates to normalised ones.
    fn normalise(&self) -> Transform {
        Transform([
            [1.0 / self.scale, 0.0, -self.centre_x / self.scale],
            [0.0, 1.0 / self.scale, -self.centre_y / self.scale],
            [0.0, 0.0, 1.0],
        ])
    }
}

/// The selection of the pixels the sparse refinement is fitted on.
pub(crate) struct SampleSelector;

impl SampleSelector {
    /// Per cell of a `grid` x `grid` grid over `plane`, the `fraction` of its pixels
    /// with the largest gradient (those under the texture floor are never taken).
    /// With `partner` (the target plane and the index-coordinate transform from `plane`
    /// to it) a pixel ranks by the product of its gradient and that of the target plane where
    /// it lands, so the samples sit where both frames have detail even when one
    /// is more defocused than the other.
    pub(crate) fn select(
        plane: &Plane,
        partner: Option<(&Plane, &Transform)>,
        grid: u32,
        fraction: f64,
        scale: f64,
    ) -> Samples {
        let grid = grid as usize;
        let frame = Frame::of(plane, scale);
        let cells: Vec<(usize, Vec<Sample>)> = (0..grid * grid)
            .into_par_iter()
            .map(|cell| {
                (
                    cell,
                    Self::select_in_cell(plane, partner, grid, fraction, &frame, cell),
                )
            })
            .collect();
        let mut out = Samples {
            samples: Vec::new(),
            per_cell: vec![0; grid * grid],
        };
        for (cell, found) in cells {
            out.per_cell[cell] = found.len();
            out.samples.extend(found);
        }
        out
    }

    /// The samples of grid cell `cell`, in row-major order.
    fn select_in_cell(
        plane: &Plane,
        partner: Option<(&Plane, &Transform)>,
        grid: usize,
        fraction: f64,
        frame: &Frame,
        cell: usize,
    ) -> Vec<Sample> {
        let (width, height) = (plane.width as usize, plane.height as usize);
        let (cell_x, cell_y) = (cell % grid, cell / grid);
        let (x0, x1) = (
            (cell_x * width / grid).max(1),
            ((cell_x + 1) * width / grid).min(width - 1),
        );
        let (y0, y1) = (
            (cell_y * height / grid).max(1),
            ((cell_y + 1) * height / grid).min(height - 1),
        );
        let mut found = Self::candidates(plane, partner, (x0, x1), (y0, y1));
        let want =
            (((x1.saturating_sub(x0)) * (y1.saturating_sub(y0))) as f64 * fraction).ceil() as usize;
        if found.len() > want {
            found.select_nth_unstable_by(want, |first, second| second.0.total_cmp(&first.0));
            found.truncate(want);
        }
        // Row-major order within the cell keeps the sums deterministic.
        found.sort_unstable_by_key(|&(_, x, y)| (y, x));
        found
            .into_iter()
            .map(|(_, x, y)| Sample {
                offset_x: ((x as f64 - frame.centre_x) / frame.scale) as f32,
                offset_y: ((y as f64 - frame.centre_y) / frame.scale) as f32,
                reference_value: plane.data[y as usize * width + x as usize],
            })
            .collect()
    }

    /// The textured pixels of the cell spanning `columns` x `rows`, each with its score and
    /// position (score, x, y).
    fn candidates(
        plane: &Plane,
        partner: Option<(&Plane, &Transform)>,
        columns: (usize, usize),
        rows: (usize, usize),
    ) -> Vec<(f32, u32, u32)> {
        let mut found: Vec<(f32, u32, u32)> = Vec::new();
        for y in rows.0..rows.1 {
            for x in columns.0..columns.1 {
                let reference_gradient = Self::gradient_magnitude(plane, x, y);
                if reference_gradient <= TEXTURE_FLOOR {
                    continue;
                }
                let score = match partner {
                    None => reference_gradient,
                    Some((target, transform)) => {
                        let mapped = transform.apply(Point::new(x as f64, y as f64));
                        let (target_x, by) = (mapped.x.round(), mapped.y.round());
                        if !(target_x >= 1.0
                            && by >= 1.0
                            && target_x <= target.width as f64 - 2.0
                            && by <= target.height as f64 - 2.0)
                        {
                            continue;
                        }
                        let target_gradient =
                            Self::gradient_magnitude(target, target_x as usize, by as usize);
                        if target_gradient <= 0.5 * TEXTURE_FLOOR {
                            continue;
                        }
                        reference_gradient * target_gradient
                    }
                };
                found.push((score, x as u32, y as u32));
            }
        }
        found
    }

    /// The gradient magnitude of `plane` at the interior pixel `(x, y)`.
    fn gradient_magnitude(plane: &Plane, x: usize, y: usize) -> f32 {
        let width = plane.width as usize;
        let at = |x: usize, y: usize| plane.data[y * width + x];
        let gradient_x = at(x + 1, y) - at(x - 1, y);
        let gradient_y = at(x, y + 1) - at(x, y - 1);
        0.5 * gradient_x.hypot(gradient_y)
    }
}

/// Parameters of a model in normalised coordinates, at most [`MAXIMUM_PARAMETERS`].
#[derive(Clone, Copy, Debug)]
struct ModelParameters {
    model: Model,
    values: [f64; MAXIMUM_PARAMETERS],
}

impl ModelParameters {
    /// The number of parameters of `model`.
    fn count(model: Model) -> usize {
        match model {
            Model::Translation => 2,
            Model::ScaleTranslation => 3,
            Model::Similarity => 4,
            Model::Perspective => 8,
        }
    }

    /// Reads the parameters off the normalised transform `transform`, a member of `model`.
    fn from_matrix(model: Model, transform: &Transform) -> Self {
        let matrix = &transform.0;
        let mut values = [0.0; MAXIMUM_PARAMETERS];
        match model {
            Model::Translation => (values[0], values[1]) = (matrix[0][2], matrix[1][2]),
            Model::ScaleTranslation => {
                (values[0], values[1], values[2]) = (matrix[0][0], matrix[0][2], matrix[1][2])
            }
            Model::Similarity => {
                (values[0], values[1], values[2], values[3]) =
                    (matrix[0][0], matrix[1][0], matrix[0][2], matrix[1][2])
            }
            Model::Perspective => {
                let normaliser = matrix[2][2];
                values = [
                    matrix[0][0] / normaliser,
                    matrix[0][1] / normaliser,
                    matrix[0][2] / normaliser,
                    matrix[1][0] / normaliser,
                    matrix[1][1] / normaliser,
                    matrix[1][2] / normaliser,
                    matrix[2][0] / normaliser,
                    matrix[2][1] / normaliser,
                ];
            }
        }
        Self { model, values }
    }

    /// The transform these parameters stand for, in normalised coordinates.
    fn matrix(&self) -> Transform {
        let values = &self.values;
        Transform(match self.model {
            Model::Translation => [
                [1.0, 0.0, values[0]],
                [0.0, 1.0, values[1]],
                [0.0, 0.0, 1.0],
            ],
            Model::ScaleTranslation => [
                [values[0], 0.0, values[1]],
                [0.0, values[0], values[2]],
                [0.0, 0.0, 1.0],
            ],
            Model::Similarity => [
                [values[0], -values[1], values[2]],
                [values[1], values[0], values[3]],
                [0.0, 0.0, 1.0],
            ],
            Model::Perspective => [
                [values[0], values[1], values[2]],
                [values[3], values[4], values[5]],
                [values[6], values[7], 1.0],
            ],
        })
    }

    /// Where `(offset_x, offset_y)` goes, and the derivatives of both coordinates with
    /// respect to the parameters.
    fn warp(&self, offset_x: f64, offset_y: f64) -> Warp {
        let values = &self.values;
        let (mut derivative_x, mut derivative_y) =
            ([0.0; MAXIMUM_PARAMETERS], [0.0; MAXIMUM_PARAMETERS]);
        match self.model {
            Model::Translation => {
                (derivative_x[0], derivative_y[1]) = (1.0, 1.0);
                (
                    offset_x + values[0],
                    offset_y + values[1],
                    derivative_x,
                    derivative_y,
                )
            }
            Model::ScaleTranslation => {
                (
                    derivative_x[0],
                    derivative_x[1],
                    derivative_y[0],
                    derivative_y[2],
                ) = (offset_x, 1.0, offset_y, 1.0);
                (
                    values[0] * offset_x + values[1],
                    values[0] * offset_y + values[2],
                    derivative_x,
                    derivative_y,
                )
            }
            Model::Similarity => {
                (derivative_x[0], derivative_x[1], derivative_x[2]) = (offset_x, -offset_y, 1.0);
                (derivative_y[0], derivative_y[1], derivative_y[3]) = (offset_y, offset_x, 1.0);
                (
                    values[0] * offset_x - values[1] * offset_y + values[2],
                    values[1] * offset_x + values[0] * offset_y + values[3],
                    derivative_x,
                    derivative_y,
                )
            }
            Model::Perspective => self.warp_perspective(offset_x, offset_y),
        }
    }

    /// The warp of the perspective model: the mapped point and both derivative vectors.
    fn warp_perspective(&self, offset_x: f64, offset_y: f64) -> Warp {
        let values = &self.values;
        let (mut derivative_x, mut derivative_y) =
            ([0.0; MAXIMUM_PARAMETERS], [0.0; MAXIMUM_PARAMETERS]);
        let denominator = values[6] * offset_x + values[7] * offset_y + 1.0;
        let x = (values[0] * offset_x + values[1] * offset_y + values[2]) / denominator;
        let y = (values[3] * offset_x + values[4] * offset_y + values[5]) / denominator;
        let inverse_denominator = 1.0 / denominator;
        (derivative_x[0], derivative_x[1], derivative_x[2]) = (
            offset_x * inverse_denominator,
            offset_y * inverse_denominator,
            inverse_denominator,
        );
        (derivative_y[3], derivative_y[4], derivative_y[5]) = (
            offset_x * inverse_denominator,
            offset_y * inverse_denominator,
            inverse_denominator,
        );
        (derivative_x[6], derivative_x[7]) = (
            -x * offset_x * inverse_denominator,
            -x * offset_y * inverse_denominator,
        );
        (derivative_y[6], derivative_y[7]) = (
            -y * offset_x * inverse_denominator,
            -y * offset_y * inverse_denominator,
        );
        (x, y, derivative_x, derivative_y)
    }

    /// These parameters moved by `factor` times `delta`.
    fn plus(&self, delta: &[f64; MAXIMUM_PARAMETERS], factor: f64) -> Self {
        let mut out = *self;
        for (value, step) in out.values.iter_mut().zip(delta) {
            *value += factor * step;
        }
        out
    }
}

/// Bilinear interpolation of a plane.
struct Bilinear;

impl Bilinear {
    /// Bilinear value of `plane` at pixel index coordinates; the caller keeps the
    /// position inside the plane.
    fn value(plane: &Plane, x: f64, y: f64) -> f32 {
        let width = plane.width as usize;
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = (
            (x0 + 1).min(width - 1),
            (y0 + 1).min(plane.height as usize - 1),
        );
        let (fraction_x, fraction_y) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        let at = |x: usize, y: usize| plane.data[y * width + x];
        let top = at(x0, y0) * (1.0 - fraction_x) + at(x1, y0) * fraction_x;
        let bottom = at(x0, y1) * (1.0 - fraction_x) + at(x1, y1) * fraction_x;
        top * (1.0 - fraction_y) + bottom * fraction_y
    }
}

/// The warped sample of the target plane with its parameter derivatives; `None` outside.
struct SampleRecord {
    reference_value: f32,
    target_value: f32,
    jacobian: [f32; MAXIMUM_PARAMETERS],
}

impl SampleRecord {
    /// The record of sample `sample` under `parameters`, or `None` when it lands outside `target`.
    fn evaluate(
        sample: &Sample,
        parameters: &ModelParameters,
        target_frame: &Frame,
        target: &Plane,
        parameter_count: usize,
    ) -> Option<SampleRecord> {
        let (u2, warped_y, derivative_x, derivative_y) =
            parameters.warp(sample.offset_x as f64, sample.offset_y as f64);
        let (x, y) = (
            target_frame.centre_x + target_frame.scale * u2,
            target_frame.centre_y + target_frame.scale * warped_y,
        );
        let (width, height) = (target.width as f64, target.height as f64);
        if !(x >= 1.0 && y >= 1.0 && x <= width - 2.0 && y <= height - 2.0) {
            return None;
        }
        let gradient_x = 0.5
            * (Bilinear::value(target, x + 1.0, y) - Bilinear::value(target, x - 1.0, y)) as f64;
        let gradient_y = 0.5
            * (Bilinear::value(target, x, y + 1.0) - Bilinear::value(target, x, y - 1.0)) as f64;
        let mut jacobian = [0.0f32; MAXIMUM_PARAMETERS];
        for parameter in 0..parameter_count {
            jacobian[parameter] = (target_frame.scale
                * (gradient_x * derivative_x[parameter] + gradient_y * derivative_y[parameter]))
                as f32;
        }
        Some(SampleRecord {
            reference_value: sample.reference_value,
            target_value: Bilinear::value(target, x, y),
            jacobian,
        })
    }
}

/// The sums of the first pass over the records of a step.
#[derive(Clone, Copy, Default)]
struct Sums {
    reference_sum: f64,
    reference_square_sum: f64,
    target_sum: f64,
    target_square_sum: f64,
    jacobian_sum: [f64; MAXIMUM_PARAMETERS],
}

/// The mapped point and the derivatives of both of its coordinates with respect to the
/// parameters.
type Warp = (
    f64,
    f64,
    [f64; MAXIMUM_PARAMETERS],
    [f64; MAXIMUM_PARAMETERS],
);

/// Normal equations of one step: the matrix and the gradient.
type Normal = (
    [[f64; MAXIMUM_PARAMETERS]; MAXIMUM_PARAMETERS],
    [f64; MAXIMUM_PARAMETERS],
);

/// The means and deviations of the samples of both planes and the mean derivatives of the
/// warp: what the correlation and the normal equations of a step are measured against.
struct Moments {
    mean_reference: f64,
    mean_target: f64,
    deviation_reference: f64,
    deviation_target: f64,
    mean_derivatives: Vec<f64>,
}

impl Moments {
    /// Pass 1: the first and second moments of the `records`, for `parameter_count` parameters.
    fn of(records: &[SampleRecord], parameter_count: usize) -> Result<Moments> {
        let sample_count = records.len();
        let parts: Vec<Sums> = records
            .par_chunks(CHUNK)
            .map(|chunk| {
                let mut sums = Sums::default();
                for record in chunk {
                    let (reference_value, target_value) =
                        (record.reference_value as f64, record.target_value as f64);
                    sums.reference_sum += reference_value;
                    sums.reference_square_sum += reference_value * reference_value;
                    sums.target_sum += target_value;
                    sums.target_square_sum += target_value * target_value;
                    for parameter in 0..parameter_count {
                        sums.jacobian_sum[parameter] += record.jacobian[parameter] as f64;
                    }
                }
                sums
            })
            .collect();
        let mut totals = Sums::default();
        for sums in &parts {
            totals.reference_sum += sums.reference_sum;
            totals.reference_square_sum += sums.reference_square_sum;
            totals.target_sum += sums.target_sum;
            totals.target_square_sum += sums.target_square_sum;
            for parameter in 0..parameter_count {
                totals.jacobian_sum[parameter] += sums.jacobian_sum[parameter];
            }
        }
        let sample_total = sample_count as f64;
        let (reference_mean, target_mean) = (
            totals.reference_sum / sample_total,
            totals.target_sum / sample_total,
        );
        let (reference_deviation, target_deviation) = (
            (totals.reference_square_sum - sample_total * reference_mean * reference_mean)
                .max(0.0)
                .sqrt(),
            (totals.target_square_sum - sample_total * target_mean * target_mean)
                .max(0.0)
                .sqrt(),
        );
        if reference_deviation < 1e-9 || target_deviation < 1e-9 {
            return Err(Error::Invalid("sparse refinement: flat samples".into()));
        }
        let mean_derivatives_value: Vec<f64> = (0..parameter_count)
            .map(|parameter| totals.jacobian_sum[parameter] / sample_total)
            .collect();
        Ok(Moments {
            mean_reference: reference_mean,
            mean_target: target_mean,
            deviation_reference: reference_deviation,
            deviation_target: target_deviation,
            mean_derivatives: mean_derivatives_value,
        })
    }

    /// Pass 2: the correlation and `m = sum(bhat * J)`.
    fn correlation_and_slope(
        &self,
        records: &[SampleRecord],
        parameter_count: usize,
    ) -> (f64, [f64; MAXIMUM_PARAMETERS]) {
        let parts: Vec<(f64, [f64; MAXIMUM_PARAMETERS])> = records
            .par_chunks(CHUNK)
            .map(|chunk| {
                let mut rho = 0.0;
                let mut slope = [0.0; MAXIMUM_PARAMETERS];
                for record in chunk {
                    let reference_normalised = (record.reference_value as f64
                        - self.mean_reference)
                        / self.deviation_reference;
                    let target_normalised =
                        (record.target_value as f64 - self.mean_target) / self.deviation_target;
                    rho += reference_normalised * target_normalised;
                    for parameter in 0..parameter_count {
                        slope[parameter] += target_normalised * record.jacobian[parameter] as f64;
                    }
                }
                (rho, slope)
            })
            .collect();
        let mut rho = 0.0;
        let mut slope = [0.0; MAXIMUM_PARAMETERS];
        for (record, chunk_slope) in &parts {
            rho += record;
            for parameter in 0..parameter_count {
                slope[parameter] += chunk_slope[parameter];
            }
        }
        (rho, slope)
    }

    /// Pass 3: the normal equations of the unit-norm residual, given the `slope`.
    fn normal_system(
        &self,
        records: &[SampleRecord],
        slope: &[f64; MAXIMUM_PARAMETERS],
        parameter_count: usize,
    ) -> Normal {
        let parts: Vec<Normal> = records
            .par_chunks(CHUNK)
            .map(|chunk| {
                let mut hessian = [[0.0; MAXIMUM_PARAMETERS]; MAXIMUM_PARAMETERS];
                let mut gradient_sum = [0.0; MAXIMUM_PARAMETERS];
                for record in chunk {
                    let reference_normalised = (record.reference_value as f64
                        - self.mean_reference)
                        / self.deviation_reference;
                    let target_normalised =
                        (record.target_value as f64 - self.mean_target) / self.deviation_target;
                    let residual = reference_normalised - target_normalised;
                    let mut derivative = [0.0; MAXIMUM_PARAMETERS];
                    for parameter in 0..parameter_count {
                        derivative[parameter] = (record.jacobian[parameter] as f64
                            - self.mean_derivatives[parameter]
                            - target_normalised * slope[parameter])
                            / self.deviation_target;
                    }
                    for row in 0..parameter_count {
                        gradient_sum[row] += derivative[row] * residual;
                        for column in row..parameter_count {
                            hessian[row][column] += derivative[row] * derivative[column];
                        }
                    }
                }
                (hessian, gradient_sum)
            })
            .collect();
        let mut hessian = [[0.0; MAXIMUM_PARAMETERS]; MAXIMUM_PARAMETERS];
        let mut gradient_sum = [0.0; MAXIMUM_PARAMETERS];
        for (part_hessian, part_gradient) in &parts {
            for row in 0..parameter_count {
                gradient_sum[row] += part_gradient[row];
                for column in row..parameter_count {
                    hessian[row][column] += part_hessian[row][column];
                }
            }
        }
        for row in 0..parameter_count {
            for column in 0..row {
                hessian[row][column] = hessian[column][row];
            }
        }
        (hessian, gradient_sum)
    }
}

/// One Gauss-Newton step: the correlation at the current parameters and the update that
/// raises it.
struct Step {
    correlation: f64,
    delta: [f64; MAXIMUM_PARAMETERS],
}

impl Step {
    /// Correlation at `parameters` and the Gauss-Newton step that raises it.
    fn gauss_newton(
        samples: &[Sample],
        parameters: &ModelParameters,
        target_frame: &Frame,
        target: &Plane,
        parameter_count: usize,
    ) -> Result<Step> {
        let records: Vec<SampleRecord> = samples
            .par_iter()
            .filter_map(|sample| {
                SampleRecord::evaluate(sample, parameters, target_frame, target, parameter_count)
            })
            .collect();
        let count = records.len();
        if count < MINIMUM_SAMPLES_PER_PARAMETER * parameter_count {
            return Err(Error::Invalid(format!(
                "sparse refinement has only {n} samples inside the frame",
                n = count
            )));
        }
        let moments = Moments::of(&records, parameter_count)?;
        let (rho, slope) = moments.correlation_and_slope(&records, parameter_count);
        let (mut matrix, mut gradient) = moments.normal_system(&records, &slope, parameter_count);
        Ok(Step {
            correlation: rho,
            delta: Self::solve(&mut matrix, &mut gradient, parameter_count)?,
        })
    }

    /// Gaussian elimination with partial pivoting and a tiny ridge.
    fn solve(
        hessian: &mut [[f64; MAXIMUM_PARAMETERS]; MAXIMUM_PARAMETERS],
        gradient: &mut [f64; MAXIMUM_PARAMETERS],
        count: usize,
    ) -> Result<[f64; MAXIMUM_PARAMETERS]> {
        let trace: f64 = (0..count).map(|index| hessian[index][index]).sum();
        for (index, row) in hessian.iter_mut().enumerate().take(count) {
            row[index] += 1e-9 * trace.max(1e-30);
        }
        for column in 0..count {
            let pivot = (column..count)
                .max_by(|&first, &second| {
                    hessian[first][column]
                        .abs()
                        .total_cmp(&hessian[second][column].abs())
                })
                .unwrap_or(column);
            if hessian[pivot][column].abs() < 1e-30 {
                return Err(Error::Invalid("sparse refinement: singular system".into()));
            }
            hessian.swap(column, pivot);
            gradient.swap(column, pivot);
            for row in column + 1..count {
                let factor = hessian[row][column] / hessian[column][column];
                for index_inner in column..count {
                    hessian[row][index_inner] -= factor * hessian[column][index_inner];
                }
                gradient[row] -= factor * gradient[column];
            }
        }
        let mut x = [0.0; MAXIMUM_PARAMETERS];
        for row in (0..count).rev() {
            let tail: f64 = (row + 1..count)
                .map(|index_inner| hessian[row][index_inner] * x[index_inner])
                .sum();
            x[row] = (gradient[row] - tail) / hessian[row][row];
        }
        Ok(x)
    }
}

/// One sparse refinement: the samples of the reference plane, the target plane, the frames
/// that normalise their coordinates and the settings of the run.
pub(crate) struct SparseRefiner<'a> {
    reference: &'a Plane,
    target: &'a Plane,
    samples: &'a [Sample],
    reference_frame: Frame,
    target_frame: Frame,
    model: Model,
    settings: &'a AlignParameters,
    iterations: u32,
}

impl<'a> SparseRefiner<'a> {
    /// Refines `initial` (a transform from `reference` to `target`, a member of `model`) by
    /// Gauss-Newton on the samples of `reference`. Returns the transform and the
    /// correlation of the two planes under it. `iterations` bounds the number of
    /// updates; they stop when no corner of `reference` moves more than `convergence_pixels`.
    pub(crate) fn refine(
        reference: &Plane,
        target: &Plane,
        initial: &Transform,
        model: Model,
        parameters: &AlignParameters,
        iterations: u32,
    ) -> Result<(Transform, f64)> {
        let scale = reference.width.max(reference.height) as f64 / 2.0;
        let partner = EccRefiner::to_opencv(initial);
        let samples = SampleSelector::select(
            reference,
            Some((target, &partner)),
            parameters.sparse_grid,
            parameters.sparse_fraction,
            scale,
        );
        SparseRefiner {
            reference,
            target,
            samples: &samples.samples,
            reference_frame: Frame::of(reference, scale),
            target_frame: Frame::of(target, scale),
            model,
            settings: parameters,
            iterations,
        }
        .run(initial)
    }

    /// Gauss-Newton from `initial` on the samples: damped steps while the correlation holds,
    /// then the result snapped onto the model with its grid correlation.
    fn run(&self, initial: &Transform) -> Result<(Transform, f64)> {
        let (reference, target, samples) = (self.reference, self.target, self.samples);
        let (reference_frame, target_frame, model) =
            (&self.reference_frame, &self.target_frame, self.model);
        let parameter_count = ModelParameters::count(model);
        // Normalised transform: F = Nb * T_index * Na^-1.
        let reference_normaliser = reference_frame.normalise();
        let target_normaliser = target_frame.normalise();
        let to_pixels = |parameters: &ModelParameters| {
            target_normaliser
                .inverse()
                .compose(&parameters.matrix())
                .compose(&reference_normaliser)
        };
        let normalised = target_normaliser
            .compose(&EccRefiner::to_opencv(initial))
            .compose(&reference_normaliser.inverse());
        let mut current = ModelParameters::from_matrix(model, &normalised);
        let mut step =
            Step::gauss_newton(samples, &current, target_frame, target, parameter_count)?;
        for _ in 0..self.iterations {
            let mut scale_back = 1.0;
            let mut accepted = None;
            for _ in 0..4 {
                let candidate = current.plus(&step.delta, scale_back);
                match Step::gauss_newton(samples, &candidate, target_frame, target, parameter_count)
                {
                    Ok(next) if next.correlation + 1e-9 >= step.correlation => {
                        accepted = Some((candidate, next));
                        break;
                    }
                    _ => scale_back *= 0.5,
                }
            }
            let Some((candidate, next)) = accepted else {
                break;
            };
            let moved =
                EccRefiner::corner_shift(&to_pixels(&current), &to_pixels(&candidate), reference);
            current = candidate;
            step = next;
            if moved < self.settings.convergence_pixels {
                break;
            }
        }
        let result = Self::snap(model, &EccRefiner::from_opencv(&to_pixels(&current)));
        // `grid_correlation` works in index coordinates.
        let correlation = Self::grid_correlation(reference, target, &to_pixels(&current));
        Ok((result, correlation))
    }

    /// Removes the rounding noise of the matrix round trip, so a result is an
    /// exact member of its model.
    fn snap(model: Model, transform: &Transform) -> Transform {
        let matrix = &transform.0;
        match model {
            Model::Translation => Transform::translation(matrix[0][2], matrix[1][2]),
            Model::ScaleTranslation => {
                let scale = 0.5 * (matrix[0][0] + matrix[1][1]);
                Transform([
                    [scale, 0.0, matrix[0][2]],
                    [0.0, scale, matrix[1][2]],
                    [0.0, 0.0, 1.0],
                ])
            }
            Model::Similarity => {
                let (cosine_part, sine_part) = (
                    0.5 * (matrix[0][0] + matrix[1][1]),
                    0.5 * (matrix[1][0] - matrix[0][1]),
                );
                Transform([
                    [cosine_part, -sine_part, matrix[0][2]],
                    [sine_part, cosine_part, matrix[1][2]],
                    [0.0, 0.0, 1.0],
                ])
            }
            Model::Perspective => *transform,
        }
    }

    /// Correlation of `reference` and `target` under `transform` over a regular grid of pixels of
    /// `reference`.
    fn grid_correlation(reference: &Plane, target: &Plane, transform: &Transform) -> f64 {
        let (width, height) = (reference.width as usize, reference.height as usize);
        let (target_width, target_height) = (target.width as f64, target.height as f64);
        let rows: Vec<usize> = (1..height - 1).step_by(EVALUATION_STRIDE).collect();
        let parts: Vec<[f64; 6]> = rows
            .par_iter()
            .map(|&y| {
                let mut sums = [0.0f64; 6];
                for x in (1..width - 1).step_by(EVALUATION_STRIDE) {
                    let mapped = transform.apply(Point::new(x as f64, y as f64));
                    if !(mapped.x >= 1.0
                        && mapped.y >= 1.0
                        && mapped.x <= target_width - 2.0
                        && mapped.y <= target_height - 2.0)
                    {
                        continue;
                    }
                    let (reference_value, target_value) = (
                        reference.data[y * width + x] as f64,
                        Bilinear::value(target, mapped.x, mapped.y) as f64,
                    );
                    sums[0] += 1.0;
                    sums[1] += reference_value;
                    sums[2] += target_value;
                    sums[3] += reference_value * reference_value;
                    sums[4] += target_value * target_value;
                    sums[5] += reference_value * target_value;
                }
                sums
            })
            .collect();
        let mut transform = [0.0f64; 6];
        for part in &parts {
            for (reference, target) in transform.iter_mut().zip(part) {
                *reference += target;
            }
        }
        let count = transform[0];
        if count < 16.0 {
            return 0.0;
        }
        let covariance = transform[5] - transform[1] * transform[2] / count;
        let (reference_value, target_value) = (
            transform[3] - transform[1] * transform[1] / count,
            transform[4] - transform[2] * transform[2] / count,
        );
        if reference_value <= 1e-12 || target_value <= 1e-12 {
            return 0.0;
        }
        covariance / (reference_value * target_value).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::FeatureDetector;
    use crate::align::refine::EccRefiner;
    use crate::image::Size;
    use crate::testkit::scene::Scene;
    use crate::testkit::synthetic::ImageMetrics;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it.
    /// The frame size of the synthetic scenes of these tests.
    const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    /// The scene the sparse tests align.
    struct SparseScenes;

    impl SparseScenes {
        /// The transform the frame is rendered under.
        fn truth() -> Transform {
            let centre = Transform::translation(320.0, 213.5);
            Transform::translation(-10.0, 6.0)
                .compose(&centre)
                .compose(&Transform::similarity(1.03, 0.7f64.to_radians(), 0.0, 0.0))
                .compose(&centre.inverse())
        }

        /// The reference plane, sharper, and the frame plane under `truth`, more defocused.
        fn pair(truth: &Transform) -> (Plane, Plane) {
            let scene = Scene::new(8);
            let reference =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()))
                    .gaussian_blur(0.8);
            let target =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, truth)).gaussian_blur(2.2);
            (reference, target)
        }
    }

    /// Sparse refinement reaches the result of dense ECC on a synthetic scene.
    #[test]
    fn sparse_refinement_matches_dense_ecc_on_synthetic() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        // Every model on a pair whose truth is a member of it.
        let cases = [
            (Model::Translation, Transform::translation(4.5, -3.0)),
            (
                Model::ScaleTranslation,
                Transform::translation(4.5, -3.0)
                    .compose(&Transform::similarity(1.02, 0.0, 0.0, 0.0)),
            ),
            (Model::Similarity, SparseScenes::truth()),
            (
                Model::Perspective,
                Transform([
                    [1.01, 0.004, -4.0],
                    [-0.003, 0.995, 2.5],
                    [9e-6, -6e-6, 1.0],
                ]),
            ),
        ];
        let dense = AlignParameters {
            sparse_from_level: None,
            full_resolution_iterations: 25,
            full_resolution_rounds: 5,
            convergence_pixels: 0.001,
            ..AlignParameters::default()
        };
        let sparse = AlignParameters::default();
        for (model, truth) in cases {
            let (reference, target) = SparseScenes::pair(&truth);
            let initial = Transform::translation(1.5, -1.0).compose(&truth);
            let want =
                EccRefiner::refine_with(&reference, &target, &initial, model, &dense).unwrap();
            let got =
                EccRefiner::refine_with(&reference, &target, &initial, model, &sparse).unwrap();
            let apart = ImageMetrics::corner_error(&got, &want, SIZE);
            assert!(apart <= 0.05, "{model:?}: sparse is {apart} px from dense");
            let off_truth = ImageMetrics::corner_error(&got, &truth, SIZE);
            assert!(off_truth <= 0.3, "{model:?}: {off_truth} px from the truth");
        }
    }

    /// The sparse samples cover every cell of the grid.
    #[test]
    fn sparse_samples_cover_every_grid_cell() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = Transform::identity();
        let (reference, _) = SparseScenes::pair(&truth);
        // An 8 x 8 grid instead of 16 x 16 (light tests): at 640 x 427 a cell
        // holds 80 x 53 = 4240 px, about 40% of a 16 x 16 cell of the 2000 px
        // frame (10375 px); a 16 x 16 grid here would leave only 40 x 26 = 1040
        // px per cell.
        let grid = 8u32;
        // The normalised coordinates u, v span -1..1 over half the width.
        let selection =
            SampleSelector::select(&reference, None, grid, 0.05, reference.width as f64 / 2.0);
        assert_eq!(selection.per_cell.len(), 64);
        let cell_pixels = (reference.width / grid) * (reference.height / grid);
        for (cell, &count) in selection.per_cell.iter().enumerate() {
            assert!(
                count >= (cell_pixels as f64 * 0.05 * 0.5) as usize,
                "cell {c} has {n} samples",
                c = cell,
                n = count
            );
        }
        // Samples sit in the cells they are reported for: the extremes reach
        // both borders of the frame.
        let (offset_x_minimum, offset_x_maximum) = selection
            .samples
            .iter()
            .fold((f32::MAX, f32::MIN), |(lowest, highest), sample| {
                (lowest.min(sample.offset_x), highest.max(sample.offset_x))
            });
        assert!(
            offset_x_minimum < -0.9 && offset_x_maximum > 0.9,
            "u spans {umin}..{umax}",
            umax = offset_x_maximum,
            umin = offset_x_minimum
        );
    }
}
