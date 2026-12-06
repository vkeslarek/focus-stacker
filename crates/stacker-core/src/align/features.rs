//! SIFT matching of two luminance planes and robust model estimation.
//!
//! Points are continuous pixel coordinates (centres at `i + 0.5`) of plane `a`
//! (the reference side) and plane `b`; an estimate maps `a` to `b`.

use super::model::{Model, Point, Transform};
use crate::image::{Plane, Rgb16};
use crate::{Error, Result};
use opencv::core::{CV_8U, DMatch, KeyPoint, Mat, Point2f, Vector, no_array};
use opencv::features2d::{BFMatcher, DescriptorMatcherTraitConst, SIFT};
use opencv::prelude::*;

/// A match counts only when its best distance is under this fraction of the second best.
const RATIO_TEST: f32 = 0.75;
/// Reprojection error under which a match is an inlier, in working pixels.
pub const INLIER_PIXELS: f64 = 3.0;
/// The number of RANSAC iterations of the robust fit.
const RANSAC_ITERATIONS: usize = 2000;

/// Matched points: `.0` in plane `a`, `.1` in plane `b`.
#[derive(Clone, Debug)]
pub struct Matches {
    /// The matched points of the two planes.
    pub pairs: Vec<(Point, Point)>,
    /// The width of plane `a` in pixels, for the coverage grid.
    pub width: u32,
    /// The height of plane `a` in pixels.
    pub height: u32,
}

/// A robust fit of a model to a set of matches, with its statistics.
#[derive(Clone, Debug)]
pub struct Estimate {
    /// The model that was fitted.
    pub model: Model,
    /// Maps `a` to `b`; a member of `model`.
    pub transform: Transform,
    /// The matches that agree with the fit.
    pub inliers: usize,
    /// The matches the fit was made from.
    pub matches: usize,
    /// `inliers` divided by `matches`.
    pub inlier_ratio: f64,
    /// Root mean square reprojection error of the inliers, in pixels.
    pub rmse: f64,
    /// Cells of the 4 x 4 grid over `a` that hold an inlier.
    pub coverage: usize,
    /// One flag per match.
    pub mask: Vec<bool>,
}

/// Detects SIFT keypoints and converts images to the luminance planes they are detected on.
pub struct FeatureDetector;

impl FeatureDetector {
    /// BT.709 luminance of an image as a plane in 0..=1.
    pub fn luminance(image: &Rgb16) -> Plane {
        let data = image
            .data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|pixel| {
                Rgb16::luma([
                    Rgb16::unit_from_code(pixel[0]),
                    Rgb16::unit_from_code(pixel[1]),
                    Rgb16::unit_from_code(pixel[2]),
                ])
            })
            .collect();
        Plane {
            width: image.width,
            height: image.height,
            data,
        }
    }

    /// The SIFT keypoints and descriptors of plane `plane`.
    fn detect(plane: &Plane) -> Result<Keypoints> {
        let source = plane.as_mat()?;
        let mut grey = Mat::default();
        source.convert_to(&mut grey, CV_8U, 255.0, 0.0)?;
        let mut sift = SIFT::create_def()?;
        let mut keypoints = Vector::<KeyPoint>::new();
        let mut descriptors = Mat::default();
        sift.detect_and_compute(&grey, &no_array(), &mut keypoints, &mut descriptors, false)?;
        // OpenCV keypoints use integer pixel centres.
        let points = keypoints
            .iter()
            .map(|keypoint| Point::new(keypoint.pt().x as f64 + 0.5, keypoint.pt().y as f64 + 0.5))
            .collect();
        Ok(Keypoints {
            points,
            descriptors,
        })
    }
}

/// The SIFT keypoints of one plane.
struct Keypoints {
    points: Vec<Point>,
    descriptors: Mat,
}

/// Matches the keypoints of two planes.
pub struct FeatureMatcher;

impl FeatureMatcher {
    /// SIFT keypoints of both planes matched with a 0.75 ratio test.
    pub fn match_features(reference: &Plane, target: &Plane) -> Result<Matches> {
        let (reference_keypoints, target_keypoints) = (
            FeatureDetector::detect(reference)?,
            FeatureDetector::detect(target)?,
        );
        let mut pairs = Vec::new();
        if reference_keypoints.points.len() >= 2 && target_keypoints.points.len() >= 2 {
            let matcher = BFMatcher::new(opencv::core::NORM_L2, false)?;
            let mut knn = Vector::<Vector<DMatch>>::new();
            matcher.knn_train_match_def(
                &reference_keypoints.descriptors,
                &target_keypoints.descriptors,
                &mut knn,
                2,
            )?;
            for candidates in knn.iter() {
                if candidates.len() == 2
                    && candidates.get(0)?.distance < RATIO_TEST * candidates.get(1)?.distance
                {
                    let candidates = candidates.get(0)?;
                    pairs.push((
                        reference_keypoints.points[candidates.query_idx as usize],
                        target_keypoints.points[candidates.train_idx as usize],
                    ));
                }
            }
        }
        Ok(Matches {
            pairs,
            width: reference.width,
            height: reference.height,
        })
    }
}

/// A tiny deterministic generator so an estimate is reproducible.
struct LinearCongruentialGenerator(u64);

impl LinearCongruentialGenerator {
    /// The next value below `bound`.
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % bound
    }
}

/// Robust estimation of a model from matched points: RANSAC, refits and the statistics of
/// the result.
pub struct RobustEstimator;

impl RobustEstimator {
    /// Distance in pixels between the image of `pair.0` under `transform` and `pair.1`.
    fn residual(transform: &Transform, pair: &(Point, Point)) -> f64 {
        let mapped = transform.apply(pair.0);
        (mapped.x - pair.1.x).hypot(mapped.y - pair.1.y)
    }

    /// One flag per pair: whether `transform` maps it within `INLIER_PIXELS`.
    fn mask_of(transform: &Transform, pairs: &[(Point, Point)]) -> Vec<bool> {
        pairs
            .iter()
            .map(|pair| Self::residual(transform, pair) <= INLIER_PIXELS)
            .collect()
    }

    /// The pairs flagged in `mask`.
    fn select(pairs: &[(Point, Point)], mask: &[bool]) -> Vec<(Point, Point)> {
        pairs
            .iter()
            .zip(mask)
            .filter(|(_, inlier)| **inlier)
            .map(|(pair, _)| *pair)
            .collect()
    }

    /// RANSAC for the models `fit` supports, then refits on the inliers.
    fn ransac_fit(model: Model, pairs: &[(Point, Point)]) -> Result<Transform> {
        let sample_size = if model == Model::Translation { 1 } else { 2 };
        let mut generator = LinearCongruentialGenerator(0x5EED_1234);
        let mut best: Option<(usize, Transform)> = None;
        let exhaustive = sample_size == 1 && pairs.len() <= 1500;
        let iterations = if exhaustive {
            pairs.len()
        } else {
            RANSAC_ITERATIONS
        };
        for iteration in 0..iterations {
            let sample: Vec<(Point, Point)> = if exhaustive {
                vec![pairs[iteration]]
            } else {
                let first = generator.below(pairs.len());
                let mut sample = vec![pairs[first]];
                if sample_size == 2 {
                    sample.push(pairs[generator.below(pairs.len())]);
                }
                sample
            };
            let Ok(transform) = model.fit(&sample) else {
                continue;
            };
            let count = pairs
                .iter()
                .filter(|pair| Self::residual(&transform, pair) <= INLIER_PIXELS)
                .count();
            if best
                .as_ref()
                .is_none_or(|(inlier_count, _)| count > *inlier_count)
            {
                best = Some((count, transform));
            }
        }
        let (_, mut transform) =
            best.ok_or_else(|| Error::Invalid("no model fits the matches".into()))?;
        Self::refine_on_inliers(model, pairs, &mut transform);
        Ok(transform)
    }

    /// Alternates refitting and re-selecting the inliers.
    fn refine_on_inliers(model: Model, pairs: &[(Point, Point)], transform: &mut Transform) {
        for _ in 0..3 {
            let inliers = Self::select(pairs, &Self::mask_of(transform, pairs));
            match model.fit(&inliers) {
                Ok(next) => *transform = next,
                Err(_) => return,
            }
        }
    }

    /// The points as an OpenCV vector of `f32` pairs.
    fn points_vector(points: impl Iterator<Item = Point>) -> Vector<Point2f> {
        points
            .map(|point| Point2f::new(point.x as f32, point.y as f32))
            .collect()
    }

    /// The transform held by the 3-column matrix `matrix` (2 or 3 rows).
    fn transform_from_matrix(matrix: &Mat) -> Result<Transform> {
        let rows = matrix.rows();
        let mut transform = Transform::identity();
        for row in 0..rows {
            for column in 0..3 {
                transform.0[row as usize][column as usize] = *matrix.at_2d::<f64>(row, column)?;
            }
        }
        Ok(transform)
    }

    /// A homography from RANSAC, refitted by least squares on its inliers.
    fn homography(pairs: &[(Point, Point)]) -> Result<Transform> {
        let source = Self::points_vector(pairs.iter().map(|pair| pair.0));
        let destination = Self::points_vector(pairs.iter().map(|pair| pair.1));
        let mut mask = Mat::default();
        let found = opencv::calib3d::find_homography(
            &source,
            &destination,
            &mut mask,
            opencv::calib3d::RANSAC,
            INLIER_PIXELS,
        )?;
        if found.empty() {
            return Err(Error::Invalid("no homography fits the matches".into()));
        }
        let mut transform = Self::transform_from_matrix(&found)?;
        let inliers = Self::select(pairs, &Self::mask_of(&transform, pairs));
        if inliers.len() >= 8 {
            let mut none = Mat::default();
            let refit = opencv::calib3d::find_homography(
                &Self::points_vector(inliers.iter().map(|pair| pair.0)),
                &Self::points_vector(inliers.iter().map(|pair| pair.1)),
                &mut none,
                0,
                INLIER_PIXELS,
            )?;
            if !refit.empty() {
                transform = Self::transform_from_matrix(&refit)?;
            }
        }
        Ok(transform)
    }

    /// A similarity from OpenCV's RANSAC, refitted on its inliers.
    fn similarity_ransac(pairs: &[(Point, Point)]) -> Result<Transform> {
        let source = Self::points_vector(pairs.iter().map(|pair| pair.0));
        let destination = Self::points_vector(pairs.iter().map(|pair| pair.1));
        let mut mask = Mat::default();
        let matrix = opencv::calib3d::estimate_affine_partial_2d(
            &source,
            &destination,
            &mut mask,
            opencv::calib3d::RANSAC,
            INLIER_PIXELS,
            RANSAC_ITERATIONS,
            0.999,
            10,
        )?;
        if matrix.empty() {
            return Err(Error::Invalid("no similarity fits the matches".into()));
        }
        let mut transform = Self::transform_from_matrix(&matrix)?;
        Self::refine_on_inliers(Model::Similarity, pairs, &mut transform);
        Ok(transform)
    }

    /// RMSE of `transform` over the pairs flagged in `mask`.
    pub fn rmse_on(transform: &Transform, pairs: &[(Point, Point)], mask: &[bool]) -> f64 {
        let (sum, count) = pairs.iter().zip(mask).filter(|(_, inlier)| **inlier).fold(
            (0.0, 0usize),
            |(squares, count), (pair, _)| {
                (squares + Self::residual(transform, pair).powi(2), count + 1)
            },
        );
        if count == 0 {
            f64::INFINITY
        } else {
            (sum / count as f64).sqrt()
        }
    }

    /// Robustly fits `model` to the matches.
    pub fn estimate(model: Model, matches: &Matches) -> Result<Estimate> {
        let need = match model {
            Model::Translation => 1,
            Model::ScaleTranslation | Model::Similarity => 3,
            Model::Perspective => 8,
        };
        if matches.pairs.len() < need {
            return Err(Error::Invalid(format!(
                "{model:?} needs {need} matches, got {}",
                matches.pairs.len()
            )));
        }
        let transform = match model {
            Model::Translation | Model::ScaleTranslation => {
                Self::ransac_fit(model, &matches.pairs)?
            }
            Model::Similarity => Self::similarity_ransac(&matches.pairs)?,
            Model::Perspective => Self::homography(&matches.pairs)?,
        };
        let mask = Self::mask_of(&transform, &matches.pairs);
        let inliers = mask.iter().filter(|&&inlier| inlier).count();
        let mut grid = [false; 16];
        for (pair, _) in matches
            .pairs
            .iter()
            .zip(&mask)
            .filter(|(_, inlier)| **inlier)
        {
            let column = ((pair.0.x / matches.width as f64 * 4.0).max(0.0) as usize).min(3);
            let row = ((pair.0.y / matches.height as f64 * 4.0).max(0.0) as usize).min(3);
            grid[row * 4 + column] = true;
        }
        Ok(Estimate {
            model,
            rmse: Self::rmse_on(&transform, &matches.pairs, &mask),
            transform,
            inliers,
            matches: matches.pairs.len(),
            inlier_ratio: inliers as f64 / matches.pairs.len() as f64,
            coverage: grid.iter().filter(|&&occupied| occupied).count(),
            mask,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Size;
    use crate::testkit::scene::Scene;
    use crate::testkit::synthetic::ImageMetrics;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 1000 x 667 instead of 2000 x 1333; translations scale with
    // it. The number of SIFT matches grows with the area, and the floor of
    // 100 matches below needs this size (640 px gives 97).
    /// The frame size of the synthetic scenes of these tests.
    const SIZE: Size = Size {
        width: 1000,
        height: 667,
    };

    /// The scenes the feature tests match.
    struct FeatureScenes;

    impl FeatureScenes {
        /// The matches between the test scene and the same scene seen under `transform`.
        fn matches_under(transform: &Transform) -> Matches {
            let scene = Scene::new(21);
            let reference =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()));
            let target = FeatureDetector::luminance(&Scene::render(&scene, SIZE, transform));
            FeatureMatcher::match_features(&reference, &target).unwrap()
        }

        /// A similarity of 1.03 scale, 0.8 degrees and a shift of (11.5, -8.5) about the centre.
        fn similarity_truth() -> Transform {
            let centre = Transform::translation(500.0, 333.5);
            Transform::translation(11.5, -8.5)
                .compose(&centre)
                .compose(&Transform::similarity(1.03, 0.8f64.to_radians(), 0.0, 0.0))
                .compose(&centre.inverse())
        }
    }

    /// The estimate recovers a known similarity from the features of a scene and its warped copy.
    #[test]
    fn estimate_recovers_similarity_from_features() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = FeatureScenes::similarity_truth();
        let matches = FeatureScenes::matches_under(&truth);
        assert!(
            matches.pairs.len() > 100,
            "only {} matches",
            matches.pairs.len()
        );
        let estimate = RobustEstimator::estimate(Model::Similarity, &matches).unwrap();
        let error = ImageMetrics::corner_error(&estimate.transform, &truth, SIZE);
        assert!(error < 1.0, "corner error {err}", err = error);
    }

    /// The estimate stays inside the model it was asked for.
    #[test]
    fn estimate_respects_model_degrees_of_freedom() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        // Translation-only data: shift of (15, -6) px.
        let matches = FeatureScenes::matches_under(&Transform::translation(15.0, -6.0));
        let estimate = RobustEstimator::estimate(Model::Translation, &matches).unwrap();
        let (scale, rotation, translation_x, translation_y) = estimate.transform.decompose();
        assert_eq!((scale, rotation), (1.0, 0.0));
        assert!((translation_x - 15.0).abs() < 0.5 && (translation_y + 6.0).abs() < 0.5);
        // Data with scale and rotation: the constrained fits stay in their model.
        let matches = FeatureScenes::matches_under(&FeatureScenes::similarity_truth());
        let estimate = RobustEstimator::estimate(Model::ScaleTranslation, &matches).unwrap();
        assert_eq!(estimate.transform.0[0][1], 0.0);
        assert_eq!(estimate.transform.0[1][0], 0.0);
        assert_eq!(estimate.transform.0[0][0], estimate.transform.0[1][1]);
        let estimate = RobustEstimator::estimate(Model::Translation, &matches).unwrap();
        assert_eq!(estimate.transform.decompose().0, 1.0);
        assert_eq!(estimate.transform.0[1][0], 0.0);
    }

    /// The estimate reports its inlier count and ratio.
    #[test]
    fn estimate_reports_inlier_statistics() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let matches = FeatureScenes::matches_under(&FeatureScenes::similarity_truth());
        let estimate = RobustEstimator::estimate(Model::Similarity, &matches).unwrap();
        assert_eq!(estimate.matches, matches.pairs.len());
        assert_eq!(estimate.mask.len(), matches.pairs.len());
        assert_eq!(
            estimate.inliers,
            estimate.mask.iter().filter(|&&inlier| inlier).count()
        );
        assert!(estimate.inliers >= 50);
        assert!(
            (estimate.inlier_ratio - estimate.inliers as f64 / estimate.matches as f64).abs()
                < 1e-12
        );
        assert!(
            estimate.inlier_ratio > 0.8,
            "ratio {}",
            estimate.inlier_ratio
        );
        assert!(estimate.rmse < 1.0, "rmse {}", estimate.rmse);
        assert!(estimate.coverage >= 12, "coverage {}", estimate.coverage);
        // Unrelated data has few inliers.
        let other = FeatureDetector::luminance(&Scene::render(
            &Scene::new(99),
            SIZE,
            &Transform::identity(),
        ));
        let reference = FeatureDetector::luminance(&Scene::render(
            &Scene::new(21),
            SIZE,
            &Transform::identity(),
        ));
        let junk = FeatureMatcher::match_features(&reference, &other).unwrap();
        if let Ok(junk_estimate) = RobustEstimator::estimate(Model::Similarity, &junk) {
            assert!(
                junk_estimate.inliers < 20,
                "{} inliers on unrelated scenes",
                junk_estimate.inliers
            );
        }
    }
}
