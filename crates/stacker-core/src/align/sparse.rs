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
use crate::stack::settings::AlignParams;
use crate::{Error, Result};
use rayon::prelude::*;

/// Mean gradient magnitude below which a pixel has no texture to register
/// (planes hold values in 0..=1).
const TEXTURE_FLOOR: f32 = 2e-3;
/// Samples of the final correlation: every `EVAL_STRIDE`-th pixel in both
/// directions, which makes the value comparable to the whole-image ECC one.
const EVAL_STRIDE: usize = 8;
/// Fixed reduction chunk: the sums do not depend on the thread count.
const CHUNK: usize = 8192;
/// Most parameters of any model (perspective).
const MAX_PARAMS: usize = 8;
/// Fewest samples per parameter below which the solve is refused.
const MIN_SAMPLES_PER_PARAM: usize = 50;

/// One sample of the reference plane: normalised coordinates and its value.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sample {
    u: f32,
    v: f32,
    a: f32,
}

pub(crate) struct Samples {
    pub samples: Vec<Sample>,
    /// Samples taken in each grid cell, row-major.
    pub per_cell: Vec<usize>,
}

/// Normalisation of pixel coordinates: centred on the plane, scaled so the
/// parameters are of order one whatever the resolution.
#[derive(Clone, Copy)]
struct Frame {
    cx: f64,
    cy: f64,
    scale: f64,
}

impl Frame {
    fn of(p: &Plane, scale: f64) -> Self {
        Self {
            cx: (p.width as f64 - 1.0) / 2.0,
            cy: (p.height as f64 - 1.0) / 2.0,
            scale,
        }
    }

    /// Pixel index coordinates to normalised ones.
    fn normalise(&self) -> Transform {
        Transform([
            [1.0 / self.scale, 0.0, -self.cx / self.scale],
            [0.0, 1.0 / self.scale, -self.cy / self.scale],
            [0.0, 0.0, 1.0],
        ])
    }
}

/// The selection of the pixels the sparse refinement is fitted on.
pub(crate) struct SampleSelector;

impl SampleSelector {
    /// Per cell of a `grid` x `grid` grid over `a`, the `fraction` of its pixels
    /// with the largest gradient (those under the texture floor are never taken).
    /// With `partner` (the plane `b` and the index-coordinate transform from `a`
    /// to it) a pixel ranks by the product of its gradient and that of `b` where
    /// it lands, so the samples sit where both frames have detail even when one
    /// is more defocused than the other.
    pub(crate) fn select(
        a: &Plane,
        partner: Option<(&Plane, &Transform)>,
        grid: u32,
        fraction: f64,
        scale: f64,
    ) -> Samples {
        let grid = grid as usize;
        let frame = Frame::of(a, scale);
        let cells: Vec<(usize, Vec<Sample>)> = (0..grid * grid)
            .into_par_iter()
            .map(|c| {
                (
                    c,
                    Self::select_in_cell(a, partner, grid, fraction, &frame, c),
                )
            })
            .collect();
        let mut out = Samples {
            samples: Vec::new(),
            per_cell: vec![0; grid * grid],
        };
        for (c, s) in cells {
            out.per_cell[c] = s.len();
            out.samples.extend(s);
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
        let (w, h) = (plane.width as usize, plane.height as usize);
        let (gx, gy) = (cell % grid, cell / grid);
        let (x0, x1) = ((gx * w / grid).max(1), ((gx + 1) * w / grid).min(w - 1));
        let (y0, y1) = ((gy * h / grid).max(1), ((gy + 1) * h / grid).min(h - 1));
        let mut found = Self::candidates(plane, partner, (x0, x1), (y0, y1));
        let want =
            (((x1.saturating_sub(x0)) * (y1.saturating_sub(y0))) as f64 * fraction).ceil() as usize;
        if found.len() > want {
            found.select_nth_unstable_by(want, |p, q| q.0.total_cmp(&p.0));
            found.truncate(want);
        }
        // Row-major order within the cell keeps the sums deterministic.
        found.sort_unstable_by_key(|&(_, x, y)| (y, x));
        found
            .into_iter()
            .map(|(_, x, y)| Sample {
                u: ((x as f64 - frame.cx) / frame.scale) as f32,
                v: ((y as f64 - frame.cy) / frame.scale) as f32,
                a: plane.data[y as usize * w + x as usize],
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
                let ga = Self::gradient_magnitude(plane, x, y);
                if ga <= TEXTURE_FLOOR {
                    continue;
                }
                let score = match partner {
                    None => ga,
                    Some((b, t)) => {
                        let q = t.apply(Point::new(x as f64, y as f64));
                        let (bx, by) = (q.x.round(), q.y.round());
                        if !(bx >= 1.0
                            && by >= 1.0
                            && bx <= b.width as f64 - 2.0
                            && by <= b.height as f64 - 2.0)
                        {
                            continue;
                        }
                        let gb = Self::gradient_magnitude(b, bx as usize, by as usize);
                        if gb <= 0.5 * TEXTURE_FLOOR {
                            continue;
                        }
                        ga * gb
                    }
                };
                found.push((score, x as u32, y as u32));
            }
        }
        found
    }

    /// The gradient magnitude of `a` at the interior pixel `(x, y)`.
    fn gradient_magnitude(a: &Plane, x: usize, y: usize) -> f32 {
        let w = a.width as usize;
        let at = |x: usize, y: usize| a.data[y * w + x];
        let gx = at(x + 1, y) - at(x - 1, y);
        let gy = at(x, y + 1) - at(x, y - 1);
        0.5 * gx.hypot(gy)
    }
}

/// Parameters of a model in normalised coordinates, at most [`MAX_PARAMS`].
#[derive(Clone, Copy, Debug)]
struct Params {
    model: Model,
    p: [f64; MAX_PARAMS],
}

impl Params {
    fn count(model: Model) -> usize {
        match model {
            Model::Translation => 2,
            Model::ScaleTranslation => 3,
            Model::Similarity => 4,
            Model::Perspective => 8,
        }
    }

    /// Reads the parameters off the normalised transform `f`, a member of `model`.
    fn from_matrix(model: Model, f: &Transform) -> Self {
        let m = &f.0;
        let mut p = [0.0; MAX_PARAMS];
        match model {
            Model::Translation => (p[0], p[1]) = (m[0][2], m[1][2]),
            Model::ScaleTranslation => (p[0], p[1], p[2]) = (m[0][0], m[0][2], m[1][2]),
            Model::Similarity => (p[0], p[1], p[2], p[3]) = (m[0][0], m[1][0], m[0][2], m[1][2]),
            Model::Perspective => {
                let n = m[2][2];
                p = [
                    m[0][0] / n,
                    m[0][1] / n,
                    m[0][2] / n,
                    m[1][0] / n,
                    m[1][1] / n,
                    m[1][2] / n,
                    m[2][0] / n,
                    m[2][1] / n,
                ];
            }
        }
        Self { model, p }
    }

    fn matrix(&self) -> Transform {
        let p = &self.p;
        Transform(match self.model {
            Model::Translation => [[1.0, 0.0, p[0]], [0.0, 1.0, p[1]], [0.0, 0.0, 1.0]],
            Model::ScaleTranslation => [[p[0], 0.0, p[1]], [0.0, p[0], p[2]], [0.0, 0.0, 1.0]],
            Model::Similarity => [[p[0], -p[1], p[2]], [p[1], p[0], p[3]], [0.0, 0.0, 1.0]],
            Model::Perspective => [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], 1.0]],
        })
    }

    /// Where `(u, v)` goes, and the derivatives of both coordinates with
    /// respect to the parameters.
    fn warp(&self, u: f64, v: f64) -> (f64, f64, [f64; MAX_PARAMS], [f64; MAX_PARAMS]) {
        let p = &self.p;
        let (mut du, mut dv) = ([0.0; MAX_PARAMS], [0.0; MAX_PARAMS]);
        match self.model {
            Model::Translation => {
                (du[0], dv[1]) = (1.0, 1.0);
                (u + p[0], v + p[1], du, dv)
            }
            Model::ScaleTranslation => {
                (du[0], du[1], dv[0], dv[2]) = (u, 1.0, v, 1.0);
                (p[0] * u + p[1], p[0] * v + p[2], du, dv)
            }
            Model::Similarity => {
                (du[0], du[1], du[2]) = (u, -v, 1.0);
                (dv[0], dv[1], dv[3]) = (v, u, 1.0);
                (
                    p[0] * u - p[1] * v + p[2],
                    p[1] * u + p[0] * v + p[3],
                    du,
                    dv,
                )
            }
            Model::Perspective => {
                let w = p[6] * u + p[7] * v + 1.0;
                let x = (p[0] * u + p[1] * v + p[2]) / w;
                let y = (p[3] * u + p[4] * v + p[5]) / w;
                let iw = 1.0 / w;
                (du[0], du[1], du[2]) = (u * iw, v * iw, iw);
                (dv[3], dv[4], dv[5]) = (u * iw, v * iw, iw);
                (du[6], du[7]) = (-x * u * iw, -x * v * iw);
                (dv[6], dv[7]) = (-y * u * iw, -y * v * iw);
                (x, y, du, dv)
            }
        }
    }

    fn plus(&self, delta: &[f64; MAX_PARAMS], k: f64) -> Self {
        let mut out = *self;
        for (o, d) in out.p.iter_mut().zip(delta) {
            *o += k * d;
        }
        out
    }
}

/// Bilinear interpolation of a plane.
struct Bilinear;

impl Bilinear {
    /// Bilinear value of `b` at pixel index coordinates; the caller keeps the
    /// position inside the plane.
    fn value(b: &Plane, x: f64, y: f64) -> f32 {
        let w = b.width as usize;
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(b.height as usize - 1));
        let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        let at = |x: usize, y: usize| b.data[y * w + x];
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

/// The warped sample of `b` with its parameter derivatives; `None` outside.
struct Rec {
    a: f32,
    b: f32,
    j: [f32; MAX_PARAMS],
}

impl Rec {
    /// The record of sample `s` under `params`, or `None` when it lands outside `b`.
    fn evaluate(s: &Sample, params: &Params, fb: &Frame, b: &Plane, np: usize) -> Option<Rec> {
        let (u2, v2, du, dv) = params.warp(s.u as f64, s.v as f64);
        let (x, y) = (fb.cx + fb.scale * u2, fb.cy + fb.scale * v2);
        let (w, h) = (b.width as f64, b.height as f64);
        if !(x >= 1.0 && y >= 1.0 && x <= w - 2.0 && y <= h - 2.0) {
            return None;
        }
        let gx = 0.5 * (Bilinear::value(b, x + 1.0, y) - Bilinear::value(b, x - 1.0, y)) as f64;
        let gy = 0.5 * (Bilinear::value(b, x, y + 1.0) - Bilinear::value(b, x, y - 1.0)) as f64;
        let mut j = [0.0f32; MAX_PARAMS];
        for k in 0..np {
            j[k] = (fb.scale * (gx * du[k] + gy * dv[k])) as f32;
        }
        Some(Rec {
            a: s.a,
            b: Bilinear::value(b, x, y),
            j,
        })
    }
}

/// The sums of the first pass over the records of a step.
#[derive(Clone, Copy, Default)]
struct Sums {
    a: f64,
    aa: f64,
    b: f64,
    bb: f64,
    j: [f64; MAX_PARAMS],
}

/// Normal equations of one step: the matrix and the gradient.
type Normal = ([[f64; MAX_PARAMS]; MAX_PARAMS], [f64; MAX_PARAMS]);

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
    fn of(records: &[Rec], parameter_count: usize) -> Result<Moments> {
        let sample_count = records.len();
        let parts: Vec<Sums> = records
            .par_chunks(CHUNK)
            .map(|c| {
                let mut s = Sums::default();
                for r in c {
                    let (a, b) = (r.a as f64, r.b as f64);
                    s.a += a;
                    s.aa += a * a;
                    s.b += b;
                    s.bb += b * b;
                    for k in 0..parameter_count {
                        s.j[k] += r.j[k] as f64;
                    }
                }
                s
            })
            .collect();
        let mut t = Sums::default();
        for s in &parts {
            t.a += s.a;
            t.aa += s.aa;
            t.b += s.b;
            t.bb += s.bb;
            for k in 0..parameter_count {
                t.j[k] += s.j[k];
            }
        }
        let nf = sample_count as f64;
        let (ma, mb) = (t.a / nf, t.b / nf);
        let (sa, sb) = (
            (t.aa - nf * ma * ma).max(0.0).sqrt(),
            (t.bb - nf * mb * mb).max(0.0).sqrt(),
        );
        if sa < 1e-9 || sb < 1e-9 {
            return Err(Error::Invalid("sparse refinement: flat samples".into()));
        }
        let jbar: Vec<f64> = (0..parameter_count).map(|k| t.j[k] / nf).collect();
        Ok(Moments {
            mean_reference: ma,
            mean_target: mb,
            deviation_reference: sa,
            deviation_target: sb,
            mean_derivatives: jbar,
        })
    }

    /// Pass 2: the correlation and `m = sum(bhat * J)`.
    fn correlation_and_slope(
        &self,
        records: &[Rec],
        parameter_count: usize,
    ) -> (f64, [f64; MAX_PARAMS]) {
        let parts: Vec<(f64, [f64; MAX_PARAMS])> = records
            .par_chunks(CHUNK)
            .map(|c| {
                let mut rho = 0.0;
                let mut m = [0.0; MAX_PARAMS];
                for r in c {
                    let ah = (r.a as f64 - self.mean_reference) / self.deviation_reference;
                    let bh = (r.b as f64 - self.mean_target) / self.deviation_target;
                    rho += ah * bh;
                    for k in 0..parameter_count {
                        m[k] += bh * r.j[k] as f64;
                    }
                }
                (rho, m)
            })
            .collect();
        let mut rho = 0.0;
        let mut m = [0.0; MAX_PARAMS];
        for (r, v) in &parts {
            rho += r;
            for k in 0..parameter_count {
                m[k] += v[k];
            }
        }
        (rho, m)
    }

    /// Pass 3: the normal equations of the unit-norm residual, given the slope `m`.
    fn normal_system(
        &self,
        records: &[Rec],
        slope: &[f64; MAX_PARAMS],
        parameter_count: usize,
    ) -> Normal {
        let parts: Vec<Normal> = records
            .par_chunks(CHUNK)
            .map(|c| {
                let mut h = [[0.0; MAX_PARAMS]; MAX_PARAMS];
                let mut g = [0.0; MAX_PARAMS];
                for r in c {
                    let ah = (r.a as f64 - self.mean_reference) / self.deviation_reference;
                    let bh = (r.b as f64 - self.mean_target) / self.deviation_target;
                    let res = ah - bh;
                    let mut d = [0.0; MAX_PARAMS];
                    for k in 0..parameter_count {
                        d[k] = (r.j[k] as f64 - self.mean_derivatives[k] - bh * slope[k])
                            / self.deviation_target;
                    }
                    for p in 0..parameter_count {
                        g[p] += d[p] * res;
                        for q in p..parameter_count {
                            h[p][q] += d[p] * d[q];
                        }
                    }
                }
                (h, g)
            })
            .collect();
        let mut h = [[0.0; MAX_PARAMS]; MAX_PARAMS];
        let mut g = [0.0; MAX_PARAMS];
        for (ph, pg) in &parts {
            for p in 0..parameter_count {
                g[p] += pg[p];
                for q in p..parameter_count {
                    h[p][q] += ph[p][q];
                }
            }
        }
        for p in 0..parameter_count {
            for q in 0..p {
                h[p][q] = h[q][p];
            }
        }
        (h, g)
    }
}

/// One Gauss-Newton step: the correlation at the current parameters and the update that
/// raises it.
struct Step {
    correlation: f64,
    delta: [f64; MAX_PARAMS],
}

impl Step {
    /// Correlation at `params` and the Gauss-Newton step that raises it.
    fn gauss_newton(
        samples: &[Sample],
        params: &Params,
        fb: &Frame,
        b: &Plane,
        np: usize,
    ) -> Result<Step> {
        let recs: Vec<Rec> = samples
            .par_iter()
            .filter_map(|s| Rec::evaluate(s, params, fb, b, np))
            .collect();
        let n = recs.len();
        if n < MIN_SAMPLES_PER_PARAM * np {
            return Err(Error::Invalid(format!(
                "sparse refinement has only {n} samples inside the frame"
            )));
        }
        let moments = Moments::of(&recs, np)?;
        let (rho, slope) = moments.correlation_and_slope(&recs, np);
        let (mut matrix, mut gradient) = moments.normal_system(&recs, &slope, np);
        Ok(Step {
            correlation: rho,
            delta: Self::solve(&mut matrix, &mut gradient, np)?,
        })
    }

    /// Gaussian elimination with partial pivoting and a tiny ridge.
    fn solve(
        h: &mut [[f64; MAX_PARAMS]; MAX_PARAMS],
        g: &mut [f64; MAX_PARAMS],
        n: usize,
    ) -> Result<[f64; MAX_PARAMS]> {
        let trace: f64 = (0..n).map(|i| h[i][i]).sum();
        for (i, row) in h.iter_mut().enumerate().take(n) {
            row[i] += 1e-9 * trace.max(1e-30);
        }
        for col in 0..n {
            let pivot = (col..n)
                .max_by(|&p, &q| h[p][col].abs().total_cmp(&h[q][col].abs()))
                .unwrap_or(col);
            if h[pivot][col].abs() < 1e-30 {
                return Err(Error::Invalid("sparse refinement: singular system".into()));
            }
            h.swap(col, pivot);
            g.swap(col, pivot);
            for row in col + 1..n {
                let f = h[row][col] / h[col][col];
                for k in col..n {
                    h[row][k] -= f * h[col][k];
                }
                g[row] -= f * g[col];
            }
        }
        let mut x = [0.0; MAX_PARAMS];
        for row in (0..n).rev() {
            let tail: f64 = (row + 1..n).map(|k| h[row][k] * x[k]).sum();
            x[row] = (g[row] - tail) / h[row][row];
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
    settings: &'a AlignParams,
    iterations: u32,
}

impl<'a> SparseRefiner<'a> {
    /// Refines `init` (a transform from `a` to `b`, a member of `model`) by
    /// Gauss-Newton on the samples of `a`. Returns the transform and the
    /// correlation of the two planes under it. `iterations` bounds the number of
    /// updates; they stop when no corner of `a` moves more than `convergence_px`.
    pub(crate) fn refine(
        a: &Plane,
        b: &Plane,
        init: &Transform,
        model: Model,
        params: &AlignParams,
        iterations: u32,
    ) -> Result<(Transform, f64)> {
        let scale = a.width.max(a.height) as f64 / 2.0;
        let partner = EccRefiner::to_opencv(init);
        let samples = SampleSelector::select(
            a,
            Some((b, &partner)),
            params.sparse_grid,
            params.sparse_fraction,
            scale,
        );
        SparseRefiner {
            reference: a,
            target: b,
            samples: &samples.samples,
            reference_frame: Frame::of(a, scale),
            target_frame: Frame::of(b, scale),
            model,
            settings: params,
            iterations,
        }
        .run(init)
    }

    /// Gauss-Newton from `init` on the samples: damped steps while the correlation holds,
    /// then the result snapped onto the model with its grid correlation.
    fn run(&self, init: &Transform) -> Result<(Transform, f64)> {
        let (a, b, samples) = (self.reference, self.target, self.samples);
        let (fa, fb, model) = (&self.reference_frame, &self.target_frame, self.model);
        let np = Params::count(model);
        // Normalised transform: F = Nb * T_index * Na^-1.
        let na = fa.normalise();
        let nb = fb.normalise();
        let to_pixels = |p: &Params| nb.inverse().compose(&p.matrix()).compose(&na);
        let f = nb
            .compose(&EccRefiner::to_opencv(init))
            .compose(&na.inverse());
        let mut current = Params::from_matrix(model, &f);
        let mut step = Step::gauss_newton(samples, &current, fb, b, np)?;
        for _ in 0..self.iterations {
            let mut scale_back = 1.0;
            let mut accepted = None;
            for _ in 0..4 {
                let candidate = current.plus(&step.delta, scale_back);
                match Step::gauss_newton(samples, &candidate, fb, b, np) {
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
            let moved = EccRefiner::corner_shift(&to_pixels(&current), &to_pixels(&candidate), a);
            current = candidate;
            step = next;
            if moved < self.settings.convergence_px {
                break;
            }
        }
        let result = Self::snap(model, &EccRefiner::from_opencv(&to_pixels(&current)));
        // `grid_correlation` works in index coordinates.
        let correlation = Self::grid_correlation(a, b, &to_pixels(&current));
        Ok((result, correlation))
    }

    /// Removes the rounding noise of the matrix round trip, so a result is an
    /// exact member of its model.
    fn snap(model: Model, t: &Transform) -> Transform {
        let m = &t.0;
        match model {
            Model::Translation => Transform::translation(m[0][2], m[1][2]),
            Model::ScaleTranslation => {
                let s = 0.5 * (m[0][0] + m[1][1]);
                Transform([[s, 0.0, m[0][2]], [0.0, s, m[1][2]], [0.0, 0.0, 1.0]])
            }
            Model::Similarity => {
                let (a, b) = (0.5 * (m[0][0] + m[1][1]), 0.5 * (m[1][0] - m[0][1]));
                Transform([[a, -b, m[0][2]], [b, a, m[1][2]], [0.0, 0.0, 1.0]])
            }
            Model::Perspective => *t,
        }
    }

    /// Correlation of `a` and `b` under `t` over a regular grid of pixels of `a`.
    fn grid_correlation(a: &Plane, b: &Plane, t: &Transform) -> f64 {
        let (w, h) = (a.width as usize, a.height as usize);
        let (bw, bh) = (b.width as f64, b.height as f64);
        let rows: Vec<usize> = (1..h - 1).step_by(EVAL_STRIDE).collect();
        let parts: Vec<[f64; 6]> = rows
            .par_iter()
            .map(|&y| {
                let mut s = [0.0f64; 6];
                for x in (1..w - 1).step_by(EVAL_STRIDE) {
                    let q = t.apply(Point::new(x as f64, y as f64));
                    if !(q.x >= 1.0 && q.y >= 1.0 && q.x <= bw - 2.0 && q.y <= bh - 2.0) {
                        continue;
                    }
                    let (va, vb) = (
                        a.data[y * w + x] as f64,
                        Bilinear::value(b, q.x, q.y) as f64,
                    );
                    s[0] += 1.0;
                    s[1] += va;
                    s[2] += vb;
                    s[3] += va * va;
                    s[4] += vb * vb;
                    s[5] += va * vb;
                }
                s
            })
            .collect();
        let mut t = [0.0f64; 6];
        for p in &parts {
            for (a, b) in t.iter_mut().zip(p) {
                *a += b;
            }
        }
        let n = t[0];
        if n < 16.0 {
            return 0.0;
        }
        let cov = t[5] - t[1] * t[2] / n;
        let (va, vb) = (t[3] - t[1] * t[1] / n, t[4] - t[2] * t[2] / n);
        if va <= 1e-12 || vb <= 1e-12 {
            return 0.0;
        }
        cov / (va * vb).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::FeatureDetector;
    use crate::align::refine::EccRefiner;
    use crate::image::Size;
    use crate::testkit::scene::Scene;
    use crate::testkit::synth::ImageMetrics;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it.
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
            let a =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()))
                    .gaussian_blur(0.8);
            let b =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, truth)).gaussian_blur(2.2);
            (a, b)
        }
    }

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
        let dense = AlignParams {
            sparse_from_level: None,
            full_res_iterations: 25,
            full_res_rounds: 5,
            convergence_px: 0.001,
            ..AlignParams::default()
        };
        let sparse = AlignParams::default();
        for (model, truth) in cases {
            let (a, b) = SparseScenes::pair(&truth);
            let init = Transform::translation(1.5, -1.0).compose(&truth);
            let want = EccRefiner::refine_with(&a, &b, &init, model, &dense).unwrap();
            let got = EccRefiner::refine_with(&a, &b, &init, model, &sparse).unwrap();
            let apart = ImageMetrics::corner_error(&got, &want, SIZE);
            assert!(apart <= 0.05, "{model:?}: sparse is {apart} px from dense");
            let off_truth = ImageMetrics::corner_error(&got, &truth, SIZE);
            assert!(off_truth <= 0.3, "{model:?}: {off_truth} px from the truth");
        }
    }

    #[test]
    fn sparse_samples_cover_every_grid_cell() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = Transform::identity();
        let (a, _) = SparseScenes::pair(&truth);
        // An 8 x 8 grid instead of 16 x 16 (light tests): at 640 x 427 a cell
        // holds 80 x 53 = 4240 px, about 40% of a 16 x 16 cell of the 2000 px
        // frame (10375 px); a 16 x 16 grid here would leave only 40 x 26 = 1040
        // px per cell.
        let grid = 8u32;
        // The normalised coordinates u, v span -1..1 over half the width.
        let s = SampleSelector::select(&a, None, grid, 0.05, a.width as f64 / 2.0);
        assert_eq!(s.per_cell.len(), 64);
        let cell_pixels = (a.width / grid) * (a.height / grid);
        for (c, &n) in s.per_cell.iter().enumerate() {
            assert!(
                n >= (cell_pixels as f64 * 0.05 * 0.5) as usize,
                "cell {c} has {n} samples"
            );
        }
        // Samples sit in the cells they are reported for: the extremes reach
        // both borders of the frame.
        let (umin, umax) = s.samples.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
            (lo.min(p.u), hi.max(p.u))
        });
        assert!(umin < -0.9 && umax > 0.9, "u spans {umin}..{umax}");
    }
}
