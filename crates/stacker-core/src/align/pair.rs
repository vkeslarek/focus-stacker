//! Alignment of one frame against another: matching, robust estimation and
//! ECC refinement, with the measurements the outlier detector reads.
//!
//! Metrics are measured at the matching scale: planes whose long side
//! exceeds 2000 px are reduced to 2000 px for SIFT, so pixel thresholds mean
//! the same at every working resolution.

use super::features::{Estimate, FeatureMatcher, Matches, RobustEstimator};
use super::model::{Model, Point, Transform};
use super::refine::EccRefiner;
use crate::Result;
use crate::image::Plane;
use crate::stack::settings::AlignParameters;

/// Long side at which features are matched.
pub const MATCH_LONG_SIDE: u32 = 2000;
/// Light blur before SIFT, in pixels at the matching scale.
const PREPARATION_BLUR_SIGMA: f32 = 1.5;
/// Fewer inliers than this and ECC works alone.
pub const MINIMUM_INLIERS: usize = 12;

/// The alignment of one frame to another and the measurements the outlier detector reads.
#[derive(Clone, Debug)]
pub struct PairResult {
    /// The model of the transform.
    pub model: Model,
    /// Maps plane `a` to plane `b`; a member of `model`.
    pub transform: Transform,
    /// The matches found.
    pub matches: usize,
    /// The matches that agree with the transform.
    pub inliers: usize,
    /// `inliers` divided by `matches`.
    pub inlier_ratio: f64,
    /// Inlier reprojection error at the matching scale; infinite without inliers.
    pub rmse: f64,
    /// Cells of the 4 x 4 grid over `a` that hold an inlier.
    pub coverage: usize,
    /// RMSE of a robust similarity and of a robust homography on the same matches.
    pub similarity_rmse: Option<f64>,
    /// The error of the robust homography; `None` when it could not be fitted.
    pub perspective_rmse: Option<f64>,
    /// Scale, rotation (degrees) and centre shift (fraction of the diagonal of `b`).
    pub scale: f64,
    /// The rotation in degrees.
    pub rotation_degrees: f64,
    /// The shift of the centre as a fraction of the diagonal of `b`.
    pub translation: f64,
    /// ECC reached a correlation above its floor.
    pub ecc_converged: bool,
    /// The enhanced correlation coefficient of the last ECC run.
    pub ecc_correlation: f64,
    /// Too few inliers: ECC alone found the transform.
    pub ecc_only: bool,
}

/// Matches of two planes found at the matching scale, with the scales to go
/// back to the planes' own coordinates.
pub struct PairMatches {
    /// In the coordinates of the matching scale.
    pub matches: Matches,
    scale_a: f64,
    target_scale: f64,
}

impl PairMatches {
    /// Pre-blurs, reduces and matches.
    pub fn of(reference: &Plane, target: &Plane) -> Result<PairMatches> {
        let (scale_a, target_scale) = (
            Self::matching_scale(reference),
            Self::matching_scale(target),
        );
        let matches = FeatureMatcher::match_features(
            &Self::prepared(reference, scale_a),
            &Self::prepared(target, target_scale),
        )?;
        Ok(PairMatches {
            matches,
            scale_a,
            target_scale,
        })
    }

    /// The factor that brings the long side of `plane` down to `MATCH_LONG_SIDE`, at most 1.
    fn matching_scale(plane: &Plane) -> f64 {
        (MATCH_LONG_SIDE as f64 / plane.width.max(plane.height) as f64).min(1.0)
    }

    /// `plane` reduced by `scale` and lightly blurred, ready for SIFT.
    fn prepared(plane: &Plane, scale: f64) -> Plane {
        let reduced = if scale < 1.0 {
            plane.resize_area(
                (plane.width as f64 * scale).round() as u32,
                (plane.height as f64 * scale).round() as u32,
            )
        } else {
            plane.clone()
        };
        reduced.gaussian_blur(PREPARATION_BLUR_SIGMA)
    }

    /// The uniform scaling by `scale` as a transform.
    fn scaling(scale: f64) -> Transform {
        Transform([[scale, 0.0, 0.0], [0.0, scale, 0.0], [0.0, 0.0, 1.0]])
    }

    /// Estimate in the planes' own coordinates from one at the matching scale.
    fn to_plane_coordinates(&self, transform: &Transform) -> Transform {
        Self::scaling(1.0 / self.target_scale)
            .compose(transform)
            .compose(&Self::scaling(self.scale_a))
    }
}

/// The robust estimate of the requested model on a pair's matches, with the RMSE of a
/// similarity and of a perspective fit for comparison.
struct ModelEstimates {
    chosen: Option<Estimate>,
    similarity_rmse: Option<f64>,
    perspective_rmse: Option<f64>,
}

/// What ECC settled on: the transform and how well it converged.
struct Refinement {
    transform: Transform,
    converged: bool,
    correlation: f64,
    /// Too few inliers: ECC alone found the transform.
    ecc_only: bool,
}

/// Aligns one frame against another: matching, robust estimation, ECC refinement and the
/// measurements of the result.
pub struct PairAligner;

impl PairAligner {
    /// Aligns `target` to `reference` (`reference` is the reference side).
    pub fn align(reference: &Plane, target: &Plane, model: Model) -> Result<PairResult> {
        Self::align_from(reference, target, model, None)
    }

    /// [`PairAligner::align`]; when ECC has to work alone it starts from `prior`, the
    /// result of the previous pair, instead of the identity.
    pub fn align_from(
        reference: &Plane,
        target: &Plane,
        model: Model,
        prior: Option<&Transform>,
    ) -> Result<PairResult> {
        let matches = PairMatches::of(reference, target)?;
        Self::align_matched(
            reference,
            target,
            &matches,
            model,
            prior,
            &AlignParameters::default(),
            0,
        )
    }

    /// The estimation and refinement half of [`PairAligner::align_from`], for callers
    /// that look at the matches first (Auto). ECC refines down to pyramid level
    /// `minimum_level` (0 = full resolution) with the tuning of `parameters`.
    pub fn align_matched(
        reference: &Plane,
        target: &Plane,
        matches: &PairMatches,
        model: Model,
        prior: Option<&Transform>,
        parameters: &AlignParameters,
        minimum_level: u32,
    ) -> Result<PairResult> {
        let estimates = Self::estimate_models(model, matches);
        let (initial, ecc_only) =
            Self::starting_transform(reference, target, matches, &estimates, prior);
        let refinement = Self::refine(
            reference,
            target,
            &initial,
            model,
            parameters,
            minimum_level,
            ecc_only,
        )?;
        Ok(Self::result(
            reference, target, matches, model, &estimates, refinement,
        ))
    }

    /// The estimates of `model`, of a similarity and of a perspective on the matches.
    fn estimate_models(model: Model, matches: &PairMatches) -> ModelEstimates {
        let chosen_estimate = RobustEstimator::estimate(model, &matches.matches).ok();
        let similarity_rmse = match &chosen_estimate {
            Some(estimate) if model == Model::Similarity => Some(estimate.rmse),
            _ => RobustEstimator::estimate(Model::Similarity, &matches.matches)
                .ok()
                .map(|estimate| estimate.rmse),
        };
        let perspective_rmse = match &chosen_estimate {
            Some(estimate) if model == Model::Perspective => Some(estimate.rmse),
            _ => RobustEstimator::estimate(Model::Perspective, &matches.matches)
                .ok()
                .map(|estimate| estimate.rmse),
        };
        ModelEstimates {
            chosen: chosen_estimate,
            similarity_rmse,
            perspective_rmse,
        }
    }

    /// Where ECC starts and whether it works alone: the feature estimate when it has enough
    /// inliers, else `prior` or the identity of the field of view.
    fn starting_transform(
        reference: &Plane,
        frame: &Plane,
        matches: &PairMatches,
        estimates: &ModelEstimates,
        prior: Option<&Transform>,
    ) -> (Transform, bool) {
        let reliable = estimates
            .chosen
            .as_ref()
            .filter(|estimate| estimate.inliers >= MINIMUM_INLIERS);
        match reliable {
            Some(estimate) => (matches.to_plane_coordinates(&estimate.transform), false),
            None => {
                let start = prior.copied().unwrap_or_else(|| {
                    // Same view, different pixel counts: identity of the field of view.
                    Transform([
                        [frame.width as f64 / reference.width as f64, 0.0, 0.0],
                        [0.0, frame.height as f64 / reference.height as f64, 0.0],
                        [0.0, 0.0, 1.0],
                    ])
                });
                (start, true)
            }
        }
    }

    /// ECC from `init`; a failure keeps `init` unless ECC works alone.
    fn refine(
        reference: &Plane,
        frame: &Plane,
        start: &Transform,
        model: Model,
        settings: &AlignParameters,
        last_level: u32,
        ecc_only: bool,
    ) -> Result<Refinement> {
        // SPEC_DEVIATION: ECC alone (too few feature matches) keeps dense OpenCV ECC at every level.
        // Reason: without reliable matches the start can be several pixels off and the frames can
        // differ strongly in blur; edge samples of the sharper frame then bias the sparse optimum,
        // while whole-frame ECC does not. This path is the exception, not the real stacks' path.
        let dense = AlignParameters {
            sparse_from_level: None,
            ..*settings
        };
        let settings = if ecc_only { &dense } else { settings };
        let (transform, converged, correlation) = match EccRefiner::refine_with_correlation(
            reference, frame, start, model, settings, last_level,
        ) {
            Ok(refinement) => (refinement.transform, true, refinement.correlation),
            Err(error) if ecc_only => return Err(error),
            // The feature estimate is already a member of the model.
            Err(_) => (*start, false, 0.0),
        };
        Ok(Refinement {
            transform,
            converged,
            correlation,
            ecc_only,
        })
    }

    /// The pair's result: the refined transform with the statistics of the estimate.
    fn result(
        reference: &Plane,
        frame: &Plane,
        matches: &PairMatches,
        model: Model,
        estimates: &ModelEstimates,
        refinement: Refinement,
    ) -> PairResult {
        let (matches, inliers, inlier_ratio, rmse, coverage) = match &estimates.chosen {
            Some(estimate) => (
                estimate.matches,
                estimate.inliers,
                estimate.inlier_ratio,
                estimate.rmse,
                estimate.coverage,
            ),
            None => (matches.matches.pairs.len(), 0, 0.0, f64::INFINITY, 0),
        };
        let transform = refinement.transform;
        let (scale, rotation, _, _) = transform.decompose();
        let centre = transform.apply(Point::new(
            reference.width as f64 / 2.0,
            reference.height as f64 / 2.0,
        ));
        let shift =
            (centre.x - frame.width as f64 / 2.0).hypot(centre.y - frame.height as f64 / 2.0);
        PairResult {
            model,
            transform,
            matches,
            inliers,
            inlier_ratio,
            rmse,
            coverage,
            similarity_rmse: estimates.similarity_rmse,
            perspective_rmse: estimates.perspective_rmse,
            scale,
            rotation_degrees: rotation.to_degrees(),
            translation: shift / (frame.width as f64).hypot(frame.height as f64),
            ecc_converged: refinement.converged,
            ecc_correlation: refinement.correlation,
            ecc_only: refinement.ecc_only,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::FeatureDetector;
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

    /// The scene the pair tests align.
    struct PairScenes;

    impl PairScenes {
        /// The transform the second frame is rendered under.
        fn truth() -> Transform {
            let centre = Transform::translation(320.0, 213.5);
            Transform::translation(2.0, -1.5)
                .compose(&centre)
                .compose(&Transform::similarity(1.012, 0.3f64.to_radians(), 0.0, 0.0))
                .compose(&centre.inverse())
        }

        /// The luminance planes of the scene, the second under `truth` and blurred by
        /// `target_blur`.
        fn planes(truth: &Transform, target_blur: f32) -> (Plane, Plane) {
            let scene = Scene::new(14);
            let reference =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()));
            let target = FeatureDetector::luminance(&Scene::render(&scene, SIZE, truth));
            (reference, target.gaussian_blur(target_blur))
        }
    }

    /// Aligning a pair returns its transform and its metrics.
    #[test]
    fn align_pair_returns_transform_and_metrics() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = PairScenes::truth();
        let (reference, target) = PairScenes::planes(&truth, 1.0);
        let result = PairAligner::align(&reference, &target, Model::Similarity).unwrap();
        assert!(ImageMetrics::corner_error(&result.transform, &truth, SIZE) <= 0.3);
        assert!(!result.ecc_only && result.ecc_converged && result.ecc_correlation > 0.9);
        assert_eq!(result.model, Model::Similarity);
        assert!(result.inliers >= MINIMUM_INLIERS && result.inliers <= result.matches);
        assert!(
            (result.inlier_ratio - result.inliers as f64 / result.matches as f64).abs() < 1e-12
        );
        assert!(
            result.rmse < 1.0 && result.coverage >= 8,
            "{} {}",
            result.rmse,
            result.coverage
        );
        assert!((result.scale - 1.012).abs() < 1e-3);
        assert!((result.rotation_degrees - 0.3).abs() < 0.02);
        assert!(result.translation > 0.0 && result.translation < 0.03);
        // Similarity data: a homography explains it no better.
        let (similarity, perspective) = (
            result.similarity_rmse.unwrap(),
            result.perspective_rmse.unwrap(),
        );
        assert!(
            perspective <= similarity * 1.1 + 0.05,
            "similarity {s}, perspective {p}",
            p = perspective,
            s = similarity
        );
    }

    /// With too few features, the pair is aligned by ECC alone.
    #[test]
    fn align_pair_falls_back_to_ecc_with_few_features() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = PairScenes::truth();
        // Frame b is blurred (sigma 12 px) until SIFT finds fewer than 12
        // inliers. The user ordered light tests: on this 640 px frame, the 32 px
        // sigma of the 2000 px version leaves ECC too little to converge on
        // (corner error 6 px), while 12 px still takes SIFT below 12 inliers
        // (7) and ECC alone recovers the pair (0.25 px, bound 1 px).
        let (reference, target) = PairScenes::planes(&truth, 12.0);
        let result = PairAligner::align(&reference, &target, Model::Similarity).unwrap();
        assert!(result.ecc_only, "{} inliers", result.inliers);
        assert!(result.inliers < MINIMUM_INLIERS);
        let error = ImageMetrics::corner_error(&result.transform, &truth, SIZE);
        assert!(error <= 1.0, "corner error {err}", err = error);
    }
}
