//! Transforms between frames and their least-squares fits.
//!
//! Coordinates are continuous pixel coordinates: pixel `(i, j)` covers
//! `[i, i + 1) x [j, j + 1)` and its centre is `(i + 0.5, j + 0.5)`. Scaling an
//! image by `s` therefore scales its coordinates by `s`.

use crate::{Error, Result};

/// A point in continuous pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// The horizontal coordinate.
    pub x: f64,
    /// The vertical coordinate.
    pub y: f64,
}

impl Point {
    /// The point at (`x`, `y`).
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
    /// 8 degrees of freedom: a homography.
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
        let count = pairs.len() as f64;
        let mean = |component: fn(&(Point, Point)) -> Point| {
            let (sum_x, sum_y) = pairs
                .iter()
                .map(component)
                .fold((0.0, 0.0), |total, point| {
                    (total.0 + point.x, total.1 + point.y)
                });
            Point::new(sum_x / count, sum_y / count)
        };
        let (source_mean, target_mean) = (mean(|point| point.0), mean(|point| point.1));
        // Centred sums: dot = sum a.b, cross = sum a x b, var = sum |a|^2.
        let (mut dot, mut cross, mut variance) = (0.0, 0.0, 0.0);
        for (source, target) in pairs {
            let (source_offset_x, source_offset_y, target_offset_x, target_offset_y) = (
                source.x - source_mean.x,
                source.y - source_mean.y,
                target.x - target_mean.x,
                target.y - target_mean.y,
            );
            dot += source_offset_x * target_offset_x + source_offset_y * target_offset_y;
            cross += source_offset_x * target_offset_y - source_offset_y * target_offset_x;
            variance += source_offset_x * source_offset_x + source_offset_y * source_offset_y;
        }
        let (cosine, sine) = match self {
            Model::Translation => (1.0, 0.0),
            Model::ScaleTranslation | Model::Similarity if variance <= 0.0 => {
                return Err(Error::Invalid("all reference points coincide".into()));
            }
            Model::ScaleTranslation => (dot / variance, 0.0),
            Model::Similarity => (dot / variance, cross / variance),
            Model::Perspective => {
                return Err(Error::Invalid("fit does not support Perspective".into()));
            }
        };
        let translation_x = target_mean.x - (cosine * source_mean.x - sine * source_mean.y);
        let translation_y = target_mean.y - (sine * source_mean.x + cosine * source_mean.y);
        Ok(Transform([
            [cosine, -sine, translation_x],
            [sine, cosine, translation_y],
            [0.0, 0.0, 1.0],
        ]))
    }
}

/// What the user picks in the wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformMode {
    /// Fit scale and translation, similarity and perspective and keep the simplest that explains
    /// the matches.
    Auto,
    /// Move the frames only; no scale or rotation.
    Reposition,
    /// One scale and a translation.
    ScaleTranslation,
    /// Scale, rotation and translation.
    Similarity,
    /// A full perspective transform.
    Perspective,
}

/// Maps reference pixel coordinates to frame pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform(pub [[f64; 3]; 3]);

impl Transform {
    /// The transform that leaves every point where it is.
    pub fn identity() -> Self {
        Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
    }

    /// The transform that shifts every point by (`translation_x`, `translation_y`).
    pub fn translation(translation_x: f64, translation_y: f64) -> Self {
        Self([
            [1.0, 0.0, translation_x],
            [0.0, 1.0, translation_y],
            [0.0, 0.0, 1.0],
        ])
    }

    /// `p -> scale * R(rotation) * p + (tx, ty)`, rotation in radians.
    pub fn similarity(scale: f64, rotation: f64, translation_x: f64, translation_y: f64) -> Self {
        let (sine, cosine) = rotation.sin_cos();
        Self([
            [scale * cosine, -scale * sine, translation_x],
            [scale * sine, scale * cosine, translation_y],
            [0.0, 0.0, 1.0],
        ])
    }

    /// Applies `other` first, then `self`.
    pub fn compose(&self, other: &Transform) -> Transform {
        let (left, right) = (&self.0, &other.0);
        let mut product = [[0.0; 3]; 3];
        for (row_index, row) in product.iter_mut().enumerate() {
            for (column, cell) in row.iter_mut().enumerate() {
                *cell = (0..3)
                    .map(|inner| left[row_index][inner] * right[inner][column])
                    .sum();
            }
        }
        Transform(product)
    }

    /// `None` when the matrix is singular.
    pub fn try_inverse(&self) -> Option<Transform> {
        let matrix = &self.0;
        let cofactor =
            |first_row: usize, second_row: usize, first_column: usize, second_column: usize| {
                matrix[first_row][first_column] * matrix[second_row][second_column]
                    - matrix[first_row][second_column] * matrix[second_row][first_column]
            };
        let determinant = matrix[0][0] * cofactor(1, 2, 1, 2) - matrix[0][1] * cofactor(1, 2, 0, 2)
            + matrix[0][2] * cofactor(1, 2, 0, 1);
        if determinant.abs() < 1e-300 {
            return None;
        }
        let inverse = [
            [
                cofactor(1, 2, 1, 2),
                -cofactor(0, 2, 1, 2),
                cofactor(0, 1, 1, 2),
            ],
            [
                -cofactor(1, 2, 0, 2),
                cofactor(0, 2, 0, 2),
                -cofactor(0, 1, 0, 2),
            ],
            [
                cofactor(1, 2, 0, 1),
                -cofactor(0, 2, 0, 1),
                cofactor(0, 1, 0, 1),
            ],
        ];
        Some(Transform(
            inverse.map(|row| row.map(|cell| cell / determinant)),
        ))
    }

    /// Panics on a singular matrix; transforms built by this crate are invertible.
    pub fn inverse(&self) -> Transform {
        self.try_inverse().expect("singular transform")
    }

    /// The image of `point` under the transform, with the perspective division.
    pub fn apply(&self, point: Point) -> Point {
        let matrix = &self.0;
        let denominator = matrix[2][0] * point.x + matrix[2][1] * point.y + matrix[2][2];
        Point {
            x: (matrix[0][0] * point.x + matrix[0][1] * point.y + matrix[0][2]) / denominator,
            y: (matrix[1][0] * point.x + matrix[1][1] * point.y + matrix[1][2]) / denominator,
        }
    }

    /// The same transform for images scaled by `scale_x` and `scale_y`: `S T S^-1`.
    pub fn scaled(&self, scale_x: f64, scale_y: f64) -> Transform {
        let scaling = Transform([[scale_x, 0.0, 0.0], [0.0, scale_y, 0.0], [0.0, 0.0, 1.0]]);
        let inverse_scaling = Transform([
            [1.0 / scale_x, 0.0, 0.0],
            [0.0, 1.0 / scale_y, 0.0],
            [0.0, 0.0, 1.0],
        ]);
        scaling.compose(self).compose(&inverse_scaling)
    }

    /// `(scale, rotation in radians, tx, ty)` of the similarity part: the
    /// scale is the length of the first column, the rotation its angle.
    pub fn decompose(&self) -> (f64, f64, f64, f64) {
        let matrix = &self.0;
        (
            matrix[0][0].hypot(matrix[1][0]),
            matrix[1][0].atan2(matrix[0][0]),
            matrix[0][2],
            matrix[1][2],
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
                .map(|index| {
                    let index = index as f64;
                    Point::new(
                        100.0 + 37.0 * (index * 1.7).sin() * index,
                        80.0 + 29.0 * (index * 0.9).cos() * index,
                    )
                })
                .collect()
        }

        /// The points paired with their images under `transform`.
        fn pairs(transform: &Transform) -> Vec<(Point, Point)> {
            FitPoints::points()
                .into_iter()
                .map(|point| (point, transform.apply(point)))
                .collect()
        }

        /// Whether `first` and `second` are within `tolerance` on both axes.
        fn close(first: Point, second: Point, tolerance: f64) -> bool {
            (first.x - second.x).abs() < tolerance && (first.y - second.y).abs() < tolerance
        }
    }

    /// A similarity fit recovers the exact transform from exact point pairs.
    #[test]
    fn fit_recovers_exact_similarity_from_points() {
        let truth = Transform::similarity(1.037, 0.9f64.to_radians(), 31.5, -12.25);
        let fitted = Model::Similarity.fit(&FitPoints::pairs(&truth)).unwrap();
        for point in FitPoints::points() {
            assert!(FitPoints::close(
                fitted.apply(point),
                truth.apply(point),
                1e-9
            ));
        }
        let (scale, rotation, translation_x, translation_y) = fitted.decompose();
        assert!((scale - 1.037).abs() < 1e-12);
        assert!((rotation - 0.9f64.to_radians()).abs() < 1e-12);
        assert!((translation_x - 31.5).abs() < 1e-9 && (translation_y + 12.25).abs() < 1e-9);
    }

    /// A scale-and-translation fit has no rotation.
    #[test]
    fn fit_scale_translation_has_zero_rotation() {
        // Exact scale+translation data is recovered.
        let truth = Transform::similarity(1.04, 0.0, 12.0, 7.0);
        let fitted = Model::ScaleTranslation
            .fit(&FitPoints::pairs(&truth))
            .unwrap();
        for point in FitPoints::points() {
            assert!(FitPoints::close(
                fitted.apply(point),
                truth.apply(point),
                1e-9
            ));
        }
        // Rotated data still gives a rotation-free result.
        let rotated = Transform::similarity(1.04, 1.0f64.to_radians(), 12.0, 7.0);
        let fitted = Model::ScaleTranslation
            .fit(&FitPoints::pairs(&rotated))
            .unwrap();
        assert_eq!(fitted.0[1][0], 0.0);
        assert_eq!(fitted.0[0][1], 0.0);
        let (scale, rotation, _, _) = fitted.decompose();
        assert_eq!(rotation, 0.0);
        assert!((scale - 1.04).abs() < 1e-3);
    }

    /// A translation fit has unit scale.
    #[test]
    fn fit_translation_has_unit_scale() {
        let truth = Transform::similarity(1.05, 0.5f64.to_radians(), 5.0, -3.0);
        let data = FitPoints::pairs(&truth);
        let fitted = Model::Translation.fit(&data).unwrap();
        let (scale, rotation, translation_x, translation_y) = fitted.decompose();
        assert_eq!((scale, rotation), (1.0, 0.0));
        // The offset is the mean displacement.
        let count = data.len() as f64;
        let mean_x = data
            .iter()
            .map(|(source, target)| target.x - source.x)
            .sum::<f64>()
            / count;
        let mean_y = data
            .iter()
            .map(|(source, target)| target.y - source.y)
            .sum::<f64>()
            / count;
        assert!((translation_x - mean_x).abs() < 1e-9 && (translation_y - mean_y).abs() < 1e-9);
        assert!(Model::Similarity.fit(&data[..1]).is_err());
        assert!(Model::Perspective.fit(&data).is_err());
    }

    /// Composing a transform with its inverse gives the identity.
    #[test]
    fn compose_and_inverse_are_consistent() {
        let first = Transform::similarity(1.02, 0.3, 10.0, -4.0);
        let second = Transform([[1.1, 0.05, 3.0], [-0.02, 0.97, 8.0], [1e-5, 2e-5, 1.0]]);
        for point in FitPoints::points() {
            // compose applies the right-hand transform first.
            assert!(FitPoints::close(
                first.compose(&second).apply(point),
                first.apply(second.apply(point)),
                1e-9
            ));
            assert!(FitPoints::close(
                second.inverse().apply(second.apply(point)),
                point,
                1e-7
            ));
            assert!(FitPoints::close(
                first.inverse().apply(first.apply(point)),
                point,
                1e-9
            ));
        }
        let id = first.compose(&first.inverse());
        for (row_index, row) in id.0.iter().enumerate() {
            for (column, cell) in row.iter().enumerate() {
                assert!((cell - if row_index == column { 1.0 } else { 0.0 }).abs() < 1e-12);
            }
        }
        assert!(Transform([[0.0; 3]; 3]).try_inverse().is_none());
    }

    /// A transform scaled with `scaled` maps scaled points as the original maps the originals.
    #[test]
    fn scaled_transform_maps_scaled_points() {
        let transform = Transform::similarity(1.03, 0.4f64.to_radians(), 20.0, -6.0);
        let (scale_x, scale_y) = (0.5, 0.25);
        let scaled = transform.scaled(scale_x, scale_y);
        for point in FitPoints::points() {
            let mapped = transform.apply(point);
            let want = Point::new(mapped.x * scale_x, mapped.y * scale_y);
            assert!(FitPoints::close(
                scaled.apply(Point::new(point.x * scale_x, point.y * scale_y)),
                want,
                1e-9
            ));
        }
    }
}
