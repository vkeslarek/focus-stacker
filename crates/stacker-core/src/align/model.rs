//! Transforms between frames and their least-squares fits.
//!
//! Coordinates are continuous pixel coordinates: pixel `(i, j)` covers
//! `[i, i + 1) x [j, j + 1)` and its centre is `(i + 0.5, j + 0.5)`. Scaling an
//! image by `s` therefore scales its coordinates by `s`.

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// The geometric family a transform is fitted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// 2 degrees of freedom.
    Translation,
    /// 3 degrees of freedom: one scale and a translation.
    ScaleTranslation,
    /// 4 degrees of freedom.
    Similarity,
    Perspective,
}

impl Model {
    /// Least-squares transform taking each `.0` (reference point) to its `.1`
    /// (frame point). Translation, scale+translation and similarity only.
    pub fn fit(self, pairs: &[(Point, Point)]) -> Result<Transform> {
        let need = if self == Model::Translation { 1 } else { 2 };
        if pairs.len() < need {
            return Err(Error::Invalid(format!(
                "{self:?} fit needs {need} point pairs, got {}",
                pairs.len()
            )));
        }
        let n = pairs.len() as f64;
        let mean = |f: fn(&(Point, Point)) -> Point| {
            let (sx, sy) = pairs
                .iter()
                .map(f)
                .fold((0.0, 0.0), |a, p| (a.0 + p.x, a.1 + p.y));
            Point::new(sx / n, sy / n)
        };
        let (ma, mb) = (mean(|p| p.0), mean(|p| p.1));
        // Centred sums: dot = sum a.b, cross = sum a x b, var = sum |a|^2.
        let (mut dot, mut cross, mut var) = (0.0, 0.0, 0.0);
        for (a, b) in pairs {
            let (ax, ay, bx, by) = (a.x - ma.x, a.y - ma.y, b.x - mb.x, b.y - mb.y);
            dot += ax * bx + ay * by;
            cross += ax * by - ay * bx;
            var += ax * ax + ay * ay;
        }
        let (c, s) = match self {
            Model::Translation => (1.0, 0.0),
            Model::ScaleTranslation | Model::Similarity if var <= 0.0 => {
                return Err(Error::Invalid("all reference points coincide".into()));
            }
            Model::ScaleTranslation => (dot / var, 0.0),
            Model::Similarity => (dot / var, cross / var),
            Model::Perspective => {
                return Err(Error::Invalid("fit does not support Perspective".into()));
            }
        };
        let tx = mb.x - (c * ma.x - s * ma.y);
        let ty = mb.y - (s * ma.x + c * ma.y);
        Ok(Transform([[c, -s, tx], [s, c, ty], [0.0, 0.0, 1.0]]))
    }
}

/// What the user picks in the wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformMode {
    Auto,
    Reposition,
    ScaleTranslation,
    Similarity,
    Perspective,
}

/// Maps reference pixel coordinates to frame pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub [[f64; 3]; 3]);

impl Transform {
    pub fn identity() -> Self {
        Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
    }

    pub fn translation(tx: f64, ty: f64) -> Self {
        Self([[1.0, 0.0, tx], [0.0, 1.0, ty], [0.0, 0.0, 1.0]])
    }

    /// `p -> scale * R(rotation) * p + (tx, ty)`, rotation in radians.
    pub fn similarity(scale: f64, rotation: f64, tx: f64, ty: f64) -> Self {
        let (s, c) = rotation.sin_cos();
        Self([
            [scale * c, -scale * s, tx],
            [scale * s, scale * c, ty],
            [0.0, 0.0, 1.0],
        ])
    }

    /// Applies `other` first, then `self`.
    pub fn compose(&self, other: &Transform) -> Transform {
        let (a, b) = (&self.0, &other.0);
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        Transform(m)
    }

    /// `None` when the matrix is singular.
    pub fn try_inverse(&self) -> Option<Transform> {
        let m = &self.0;
        let cof = |r0: usize, r1: usize, c0: usize, c1: usize| {
            m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
        };
        let det = m[0][0] * cof(1, 2, 1, 2) - m[0][1] * cof(1, 2, 0, 2) + m[0][2] * cof(1, 2, 0, 1);
        if det.abs() < 1e-300 {
            return None;
        }
        let inv = [
            [cof(1, 2, 1, 2), -cof(0, 2, 1, 2), cof(0, 1, 1, 2)],
            [-cof(1, 2, 0, 2), cof(0, 2, 0, 2), -cof(0, 1, 0, 2)],
            [cof(1, 2, 0, 1), -cof(0, 2, 0, 1), cof(0, 1, 0, 1)],
        ];
        Some(Transform(inv.map(|row| row.map(|v| v / det))))
    }

    /// Panics on a singular matrix; transforms built by this crate are invertible.
    pub fn inverse(&self) -> Transform {
        self.try_inverse().expect("singular transform")
    }

    pub fn apply(&self, p: Point) -> Point {
        let m = &self.0;
        let w = m[2][0] * p.x + m[2][1] * p.y + m[2][2];
        Point {
            x: (m[0][0] * p.x + m[0][1] * p.y + m[0][2]) / w,
            y: (m[1][0] * p.x + m[1][1] * p.y + m[1][2]) / w,
        }
    }

    /// The same transform for images scaled by `sx` and `sy`: `S T S^-1`.
    pub fn scaled(&self, sx: f64, sy: f64) -> Transform {
        let s = Transform([[sx, 0.0, 0.0], [0.0, sy, 0.0], [0.0, 0.0, 1.0]]);
        let s_inv = Transform([[1.0 / sx, 0.0, 0.0], [0.0, 1.0 / sy, 0.0], [0.0, 0.0, 1.0]]);
        s.compose(self).compose(&s_inv)
    }

    /// `(scale, rotation in radians, tx, ty)` of the similarity part: the
    /// scale is the length of the first column, the rotation its angle.
    pub fn decompose(&self) -> (f64, f64, f64, f64) {
        let m = &self.0;
        (
            m[0][0].hypot(m[1][0]),
            m[1][0].atan2(m[0][0]),
            m[0][2],
            m[1][2],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sample points and pairs the fit tests use.
    struct FitPoints;

    impl FitPoints {
        /// 24 points spread over the frame.
        fn points() -> Vec<Point> {
            (0..24)
                .map(|i| {
                    let i = i as f64;
                    Point::new(
                        100.0 + 37.0 * (i * 1.7).sin() * i,
                        80.0 + 29.0 * (i * 0.9).cos() * i,
                    )
                })
                .collect()
        }

        /// The points paired with their images under `t`.
        fn pairs(t: &Transform) -> Vec<(Point, Point)> {
            FitPoints::points()
                .into_iter()
                .map(|p| (p, t.apply(p)))
                .collect()
        }

        /// Whether `a` and `b` are within `tol` on both axes.
        fn close(a: Point, b: Point, tol: f64) -> bool {
            (a.x - b.x).abs() < tol && (a.y - b.y).abs() < tol
        }
    }

    #[test]
    fn fit_recovers_exact_similarity_from_points() {
        let truth = Transform::similarity(1.037, 0.9f64.to_radians(), 31.5, -12.25);
        let fitted = Model::Similarity.fit(&FitPoints::pairs(&truth)).unwrap();
        for p in FitPoints::points() {
            assert!(FitPoints::close(fitted.apply(p), truth.apply(p), 1e-9));
        }
        let (s, r, tx, ty) = fitted.decompose();
        assert!((s - 1.037).abs() < 1e-12);
        assert!((r - 0.9f64.to_radians()).abs() < 1e-12);
        assert!((tx - 31.5).abs() < 1e-9 && (ty + 12.25).abs() < 1e-9);
    }

    #[test]
    fn fit_scale_translation_has_zero_rotation() {
        // Exact scale+translation data is recovered.
        let truth = Transform::similarity(1.04, 0.0, 12.0, 7.0);
        let fitted = Model::ScaleTranslation
            .fit(&FitPoints::pairs(&truth))
            .unwrap();
        for p in FitPoints::points() {
            assert!(FitPoints::close(fitted.apply(p), truth.apply(p), 1e-9));
        }
        // Rotated data still gives a rotation-free result.
        let rotated = Transform::similarity(1.04, 1.0f64.to_radians(), 12.0, 7.0);
        let fitted = Model::ScaleTranslation
            .fit(&FitPoints::pairs(&rotated))
            .unwrap();
        assert_eq!(fitted.0[1][0], 0.0);
        assert_eq!(fitted.0[0][1], 0.0);
        let (s, r, _, _) = fitted.decompose();
        assert_eq!(r, 0.0);
        assert!((s - 1.04).abs() < 1e-3);
    }

    #[test]
    fn fit_translation_has_unit_scale() {
        let truth = Transform::similarity(1.05, 0.5f64.to_radians(), 5.0, -3.0);
        let data = FitPoints::pairs(&truth);
        let fitted = Model::Translation.fit(&data).unwrap();
        let (s, r, tx, ty) = fitted.decompose();
        assert_eq!((s, r), (1.0, 0.0));
        // The offset is the mean displacement.
        let n = data.len() as f64;
        let mx = data.iter().map(|(a, b)| b.x - a.x).sum::<f64>() / n;
        let my = data.iter().map(|(a, b)| b.y - a.y).sum::<f64>() / n;
        assert!((tx - mx).abs() < 1e-9 && (ty - my).abs() < 1e-9);
        assert!(Model::Similarity.fit(&data[..1]).is_err());
        assert!(Model::Perspective.fit(&data).is_err());
    }

    #[test]
    fn compose_and_inverse_are_consistent() {
        let a = Transform::similarity(1.02, 0.3, 10.0, -4.0);
        let b = Transform([[1.1, 0.05, 3.0], [-0.02, 0.97, 8.0], [1e-5, 2e-5, 1.0]]);
        for p in FitPoints::points() {
            // compose applies the right-hand transform first.
            assert!(FitPoints::close(
                a.compose(&b).apply(p),
                a.apply(b.apply(p)),
                1e-9
            ));
            assert!(FitPoints::close(b.inverse().apply(b.apply(p)), p, 1e-7));
            assert!(FitPoints::close(a.inverse().apply(a.apply(p)), p, 1e-9));
        }
        let id = a.compose(&a.inverse());
        for (i, row) in id.0.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                assert!((v - if i == j { 1.0 } else { 0.0 }).abs() < 1e-12);
            }
        }
        assert!(Transform([[0.0; 3]; 3]).try_inverse().is_none());
    }

    #[test]
    fn scaled_transform_maps_scaled_points() {
        let t = Transform::similarity(1.03, 0.4f64.to_radians(), 20.0, -6.0);
        let (sx, sy) = (0.5, 0.25);
        let ts = t.scaled(sx, sy);
        for p in FitPoints::points() {
            let q = t.apply(p);
            let want = Point::new(q.x * sx, q.y * sy);
            assert!(FitPoints::close(
                ts.apply(Point::new(p.x * sx, p.y * sy)),
                want,
                1e-9
            ));
        }
    }
}
