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

const RATIO_TEST: f32 = 0.75;
/// Reprojection error under which a match is an inlier, in working pixels.
pub const INLIER_PX: f64 = 3.0;
const RANSAC_ITERATIONS: usize = 2000;

/// Matched points: `.0` in plane `a`, `.1` in plane `b`.
#[derive(Clone, Debug)]
pub struct Matches {
    pub pairs: Vec<(Point, Point)>,
    /// Size of plane `a`, for the coverage grid.
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug)]
pub struct Estimate {
    pub model: Model,
    /// Maps `a` to `b`; a member of `model`.
    pub transform: Transform,
    pub inliers: usize,
    pub matches: usize,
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
    pub fn luminance(img: &Rgb16) -> Plane {
        let data = img
            .data
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                Rgb16::luma([
                    Rgb16::unit_from_code(p[0]),
                    Rgb16::unit_from_code(p[1]),
                    Rgb16::unit_from_code(p[2]),
                ])
            })
            .collect();
        Plane {
            width: img.width,
            height: img.height,
            data,
        }
    }

    /// The SIFT keypoints and descriptors of plane `p`.
    fn detect(p: &Plane) -> Result<Keypoints> {
        let src = p.as_mat()?;
        let mut grey = Mat::default();
        src.convert_to(&mut grey, CV_8U, 255.0, 0.0)?;
        let mut sift = SIFT::create_def()?;
        let mut keypoints = Vector::<KeyPoint>::new();
        let mut descriptors = Mat::default();
        sift.detect_and_compute(&grey, &no_array(), &mut keypoints, &mut descriptors, false)?;
        // OpenCV keypoints use integer pixel centres.
        let points = keypoints
            .iter()
            .map(|k| Point::new(k.pt().x as f64 + 0.5, k.pt().y as f64 + 0.5))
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
    pub fn match_features(a: &Plane, b: &Plane) -> Result<Matches> {
        let (ka, kb) = (FeatureDetector::detect(a)?, FeatureDetector::detect(b)?);
        let mut pairs = Vec::new();
        if ka.points.len() >= 2 && kb.points.len() >= 2 {
            let matcher = BFMatcher::new(opencv::core::NORM_L2, false)?;
            let mut knn = Vector::<Vector<DMatch>>::new();
            matcher.knn_train_match_def(&ka.descriptors, &kb.descriptors, &mut knn, 2)?;
            for m in knn.iter() {
                if m.len() == 2 && m.get(0)?.distance < RATIO_TEST * m.get(1)?.distance {
                    let m = m.get(0)?;
                    pairs.push((
                        ka.points[m.query_idx as usize],
                        kb.points[m.train_idx as usize],
                    ));
                }
            }
        }
        Ok(Matches {
            pairs,
            width: a.width,
            height: a.height,
        })
    }
}

/// A tiny deterministic generator so an estimate is reproducible.
struct LinearCongruentialGenerator(u64);

impl LinearCongruentialGenerator {
    /// The next value below `n`.
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Robust estimation of a model from matched points: RANSAC, refits and the statistics of
/// the result.
pub struct RobustEstimator;

impl RobustEstimator {
    /// Distance in pixels between the image of `pair.0` under `t` and `pair.1`.
    fn residual(t: &Transform, pair: &(Point, Point)) -> f64 {
        let q = t.apply(pair.0);
        (q.x - pair.1.x).hypot(q.y - pair.1.y)
    }

    /// One flag per pair: whether `t` maps it within `INLIER_PX`.
    fn mask_of(t: &Transform, pairs: &[(Point, Point)]) -> Vec<bool> {
        pairs
            .iter()
            .map(|p| Self::residual(t, p) <= INLIER_PX)
            .collect()
    }

    /// The pairs flagged in `mask`.
    fn select(pairs: &[(Point, Point)], mask: &[bool]) -> Vec<(Point, Point)> {
        pairs
            .iter()
            .zip(mask)
            .filter(|(_, m)| **m)
            .map(|(p, _)| *p)
            .collect()
    }

    /// RANSAC for the models `fit` supports, then refits on the inliers.
    fn ransac_fit(model: Model, pairs: &[(Point, Point)]) -> Result<Transform> {
        let sample_size = if model == Model::Translation { 1 } else { 2 };
        let mut rng = LinearCongruentialGenerator(0x5EED_1234);
        let mut best: Option<(usize, Transform)> = None;
        let exhaustive = sample_size == 1 && pairs.len() <= 1500;
        let iterations = if exhaustive {
            pairs.len()
        } else {
            RANSAC_ITERATIONS
        };
        for it in 0..iterations {
            let sample: Vec<(Point, Point)> = if exhaustive {
                vec![pairs[it]]
            } else {
                let first = rng.below(pairs.len());
                let mut sample = vec![pairs[first]];
                if sample_size == 2 {
                    sample.push(pairs[rng.below(pairs.len())]);
                }
                sample
            };
            let Ok(t) = model.fit(&sample) else { continue };
            let count = pairs
                .iter()
                .filter(|p| Self::residual(&t, p) <= INLIER_PX)
                .count();
            if best.as_ref().is_none_or(|(c, _)| count > *c) {
                best = Some((count, t));
            }
        }
        let (_, mut t) = best.ok_or_else(|| Error::Invalid("no model fits the matches".into()))?;
        Self::refine_on_inliers(model, pairs, &mut t);
        Ok(t)
    }

    /// Alternates refitting and re-selecting the inliers.
    fn refine_on_inliers(model: Model, pairs: &[(Point, Point)], t: &mut Transform) {
        for _ in 0..3 {
            let inliers = Self::select(pairs, &Self::mask_of(t, pairs));
            match model.fit(&inliers) {
                Ok(next) => *t = next,
                Err(_) => return,
            }
        }
    }

    /// The points as an OpenCV vector of `f32` pairs.
    fn points_vector(pts: impl Iterator<Item = Point>) -> Vector<Point2f> {
        pts.map(|p| Point2f::new(p.x as f32, p.y as f32)).collect()
    }

    /// The transform held by the 3-column matrix `m` (2 or 3 rows).
    fn transform_from_matrix(m: &Mat) -> Result<Transform> {
        let rows = m.rows();
        let mut t = Transform::identity();
        for r in 0..rows {
            for c in 0..3 {
                t.0[r as usize][c as usize] = *m.at_2d::<f64>(r, c)?;
            }
        }
        Ok(t)
    }

    /// A homography from RANSAC, refitted by least squares on its inliers.
    fn homography(pairs: &[(Point, Point)]) -> Result<Transform> {
        let src = Self::points_vector(pairs.iter().map(|p| p.0));
        let dst = Self::points_vector(pairs.iter().map(|p| p.1));
        let mut mask = Mat::default();
        let h = opencv::calib3d::find_homography(
            &src,
            &dst,
            &mut mask,
            opencv::calib3d::RANSAC,
            INLIER_PX,
        )?;
        if h.empty() {
            return Err(Error::Invalid("no homography fits the matches".into()));
        }
        let mut t = Self::transform_from_matrix(&h)?;
        let inliers = Self::select(pairs, &Self::mask_of(&t, pairs));
        if inliers.len() >= 8 {
            let mut none = Mat::default();
            let refit = opencv::calib3d::find_homography(
                &Self::points_vector(inliers.iter().map(|p| p.0)),
                &Self::points_vector(inliers.iter().map(|p| p.1)),
                &mut none,
                0,
                INLIER_PX,
            )?;
            if !refit.empty() {
                t = Self::transform_from_matrix(&refit)?;
            }
        }
        Ok(t)
    }

    /// A similarity from OpenCV's RANSAC, refitted on its inliers.
    fn similarity_ransac(pairs: &[(Point, Point)]) -> Result<Transform> {
        let src = Self::points_vector(pairs.iter().map(|p| p.0));
        let dst = Self::points_vector(pairs.iter().map(|p| p.1));
        let mut mask = Mat::default();
        let m = opencv::calib3d::estimate_affine_partial_2d(
            &src,
            &dst,
            &mut mask,
            opencv::calib3d::RANSAC,
            INLIER_PX,
            RANSAC_ITERATIONS,
            0.999,
            10,
        )?;
        if m.empty() {
            return Err(Error::Invalid("no similarity fits the matches".into()));
        }
        let mut t = Self::transform_from_matrix(&m)?;
        Self::refine_on_inliers(Model::Similarity, pairs, &mut t);
        Ok(t)
    }

    /// RMSE of `t` over the pairs flagged in `mask`.
    pub fn rmse_on(t: &Transform, pairs: &[(Point, Point)], mask: &[bool]) -> f64 {
        let (sum, n) = pairs
            .iter()
            .zip(mask)
            .filter(|(_, m)| **m)
            .fold((0.0, 0usize), |(s, n), (p, _)| {
                (s + Self::residual(t, p).powi(2), n + 1)
            });
        if n == 0 {
            f64::INFINITY
        } else {
            (sum / n as f64).sqrt()
        }
    }

    /// Robustly fits `model` to the matches.
    pub fn estimate(model: Model, m: &Matches) -> Result<Estimate> {
        let need = match model {
            Model::Translation => 1,
            Model::ScaleTranslation | Model::Similarity => 3,
            Model::Perspective => 8,
        };
        if m.pairs.len() < need {
            return Err(Error::Invalid(format!(
                "{model:?} needs {need} matches, got {}",
                m.pairs.len()
            )));
        }
        let transform = match model {
            Model::Translation | Model::ScaleTranslation => Self::ransac_fit(model, &m.pairs)?,
            Model::Similarity => Self::similarity_ransac(&m.pairs)?,
            Model::Perspective => Self::homography(&m.pairs)?,
        };
        let mask = Self::mask_of(&transform, &m.pairs);
        let inliers = mask.iter().filter(|&&f| f).count();
        let mut grid = [false; 16];
        for (p, _) in m.pairs.iter().zip(&mask).filter(|(_, f)| **f) {
            let col = ((p.0.x / m.width as f64 * 4.0).max(0.0) as usize).min(3);
            let row = ((p.0.y / m.height as f64 * 4.0).max(0.0) as usize).min(3);
            grid[row * 4 + col] = true;
        }
        Ok(Estimate {
            model,
            rmse: Self::rmse_on(&transform, &m.pairs, &mask),
            transform,
            inliers,
            matches: m.pairs.len(),
            inlier_ratio: inliers as f64 / m.pairs.len() as f64,
            coverage: grid.iter().filter(|&&g| g).count(),
            mask,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Size;
    use crate::testkit::scene::Scene;
    use crate::testkit::synth::ImageMetrics;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 1000 x 667 instead of 2000 x 1333; translations scale with
    // it. The number of SIFT matches grows with the area, and the floor of
    // 100 matches below needs this size (640 px gives 97).
    const SIZE: Size = Size {
        width: 1000,
        height: 667,
    };

    /// The scenes the feature tests match.
    struct FeatureScenes;

    impl FeatureScenes {
        /// The matches between the test scene and the same scene seen under `t`.
        fn matches_under(t: &Transform) -> Matches {
            let scene = Scene::new(21);
            let a =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()));
            let b = FeatureDetector::luminance(&Scene::render(&scene, SIZE, t));
            FeatureMatcher::match_features(&a, &b).unwrap()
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

    #[test]
    fn estimate_recovers_similarity_from_features() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = FeatureScenes::similarity_truth();
        let m = FeatureScenes::matches_under(&truth);
        assert!(m.pairs.len() > 100, "only {} matches", m.pairs.len());
        let e = RobustEstimator::estimate(Model::Similarity, &m).unwrap();
        let err = ImageMetrics::corner_error(&e.transform, &truth, SIZE);
        assert!(err < 1.0, "corner error {err}");
    }

    #[test]
    fn estimate_respects_model_degrees_of_freedom() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        // Translation-only data: shift of (15, -6) px.
        let m = FeatureScenes::matches_under(&Transform::translation(15.0, -6.0));
        let e = RobustEstimator::estimate(Model::Translation, &m).unwrap();
        let (s, r, tx, ty) = e.transform.decompose();
        assert_eq!((s, r), (1.0, 0.0));
        assert!((tx - 15.0).abs() < 0.5 && (ty + 6.0).abs() < 0.5);
        // Data with scale and rotation: the constrained fits stay in their model.
        let m = FeatureScenes::matches_under(&FeatureScenes::similarity_truth());
        let e = RobustEstimator::estimate(Model::ScaleTranslation, &m).unwrap();
        assert_eq!(e.transform.0[0][1], 0.0);
        assert_eq!(e.transform.0[1][0], 0.0);
        assert_eq!(e.transform.0[0][0], e.transform.0[1][1]);
        let e = RobustEstimator::estimate(Model::Translation, &m).unwrap();
        assert_eq!(e.transform.decompose().0, 1.0);
        assert_eq!(e.transform.0[1][0], 0.0);
    }

    #[test]
    fn estimate_reports_inlier_statistics() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let m = FeatureScenes::matches_under(&FeatureScenes::similarity_truth());
        let e = RobustEstimator::estimate(Model::Similarity, &m).unwrap();
        assert_eq!(e.matches, m.pairs.len());
        assert_eq!(e.mask.len(), m.pairs.len());
        assert_eq!(e.inliers, e.mask.iter().filter(|&&f| f).count());
        assert!(e.inliers >= 50);
        assert!((e.inlier_ratio - e.inliers as f64 / e.matches as f64).abs() < 1e-12);
        assert!(e.inlier_ratio > 0.8, "ratio {}", e.inlier_ratio);
        assert!(e.rmse < 1.0, "rmse {}", e.rmse);
        assert!(e.coverage >= 12, "coverage {}", e.coverage);
        // Unrelated data has few inliers.
        let other = FeatureDetector::luminance(&Scene::render(
            &Scene::new(99),
            SIZE,
            &Transform::identity(),
        ));
        let a = FeatureDetector::luminance(&Scene::render(
            &Scene::new(21),
            SIZE,
            &Transform::identity(),
        ));
        let junk = FeatureMatcher::match_features(&a, &other).unwrap();
        if let Ok(j) = RobustEstimator::estimate(Model::Similarity, &junk) {
            assert!(j.inliers < 20, "{} inliers on unrelated scenes", j.inliers);
        }
    }
}
