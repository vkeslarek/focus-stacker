//! Alignment of one frame against another: matching, robust estimation and
//! ECC refinement, with the measurements the outlier detector reads.
//!
//! Metrics are measured at the matching scale: planes whose long side
//! exceeds 2000 px are reduced to 2000 px for SIFT, so pixel thresholds mean
//! the same at every working resolution.

use super::features::{FeatureMatcher, Matches, RobustEstimator};
use super::model::{Model, Point, Transform};
use super::refine::refine_with_correlation;
use crate::Result;
use crate::image::Plane;
use crate::stack::settings::AlignParams;

/// Long side at which features are matched.
pub const MATCH_LONG_SIDE: u32 = 2000;
/// Light blur before SIFT, in pixels at the matching scale.
const PRE_BLUR_SIGMA: f32 = 1.5;
/// Fewer inliers than this and ECC works alone.
pub const MIN_INLIERS: usize = 12;

#[derive(Clone, Debug)]
pub struct PairResult {
    pub model: Model,
    /// Maps plane `a` to plane `b`; a member of `model`.
    pub transform: Transform,
    pub matches: usize,
    pub inliers: usize,
    pub inlier_ratio: f64,
    /// Inlier reprojection error at the matching scale; infinite without inliers.
    pub rmse: f64,
    /// Cells of the 4 x 4 grid over `a` that hold an inlier.
    pub coverage: usize,
    /// RMSE of a robust similarity and of a robust homography on the same matches.
    pub similarity_rmse: Option<f64>,
    pub perspective_rmse: Option<f64>,
    /// Scale, rotation (degrees) and centre shift (fraction of the diagonal of `b`).
    pub scale: f64,
    pub rotation_deg: f64,
    pub translation: f64,
    /// ECC reached a correlation above its floor.
    pub ecc_converged: bool,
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
    scale_b: f64,
}

fn matching_scale(p: &Plane) -> f64 {
    (MATCH_LONG_SIDE as f64 / p.width.max(p.height) as f64).min(1.0)
}

fn prepared(p: &Plane, scale: f64) -> Plane {
    let reduced = if scale < 1.0 {
        p.resize_area(
            (p.width as f64 * scale).round() as u32,
            (p.height as f64 * scale).round() as u32,
        )
    } else {
        p.clone()
    };
    reduced.gaussian_blur(PRE_BLUR_SIGMA)
}

/// Pre-blurs, reduces and matches.
pub fn pair_matches(a: &Plane, b: &Plane) -> Result<PairMatches> {
    let (scale_a, scale_b) = (matching_scale(a), matching_scale(b));
    let matches = FeatureMatcher::match_features(&prepared(a, scale_a), &prepared(b, scale_b))?;
    Ok(PairMatches {
        matches,
        scale_a,
        scale_b,
    })
}

fn diag(s: f64) -> Transform {
    Transform([[s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, 1.0]])
}

/// Estimate in the planes' own coordinates from one at the matching scale.
fn to_plane_coordinates(t: &Transform, m: &PairMatches) -> Transform {
    diag(1.0 / m.scale_b).compose(t).compose(&diag(m.scale_a))
}

/// Aligns `b` to `a` (`a` is the reference side).
pub fn align_pair(a: &Plane, b: &Plane, model: Model) -> Result<PairResult> {
    align_pair_from(a, b, model, None)
}

/// [`align_pair`]; when ECC has to work alone it starts from `prior`, the
/// result of the previous pair, instead of the identity.
pub fn align_pair_from(
    a: &Plane,
    b: &Plane,
    model: Model,
    prior: Option<&Transform>,
) -> Result<PairResult> {
    let m = pair_matches(a, b)?;
    align_matched(a, b, &m, model, prior, &AlignParams::default(), 0)
}

/// The estimation and refinement half of [`align_pair_from`], for callers
/// that look at the matches first (Auto). ECC refines down to pyramid level
/// `min_level` (0 = full resolution) with the tuning of `params`.
pub fn align_matched(
    a: &Plane,
    b: &Plane,
    m: &PairMatches,
    model: Model,
    prior: Option<&Transform>,
    params: &AlignParams,
    min_level: u32,
) -> Result<PairResult> {
    let est = RobustEstimator::estimate(model, &m.matches).ok();
    let similarity_rmse = match &est {
        Some(e) if model == Model::Similarity => Some(e.rmse),
        _ => RobustEstimator::estimate(Model::Similarity, &m.matches)
            .ok()
            .map(|e| e.rmse),
    };
    let perspective_rmse = match &est {
        Some(e) if model == Model::Perspective => Some(e.rmse),
        _ => RobustEstimator::estimate(Model::Perspective, &m.matches)
            .ok()
            .map(|e| e.rmse),
    };
    let reliable = est.as_ref().filter(|e| e.inliers >= MIN_INLIERS);
    let (init, ecc_only) = match reliable {
        Some(e) => (to_plane_coordinates(&e.transform, m), false),
        None => {
            let start = prior.copied().unwrap_or_else(|| {
                // Same view, different pixel counts: identity of the field of view.
                Transform([
                    [b.width as f64 / a.width as f64, 0.0, 0.0],
                    [0.0, b.height as f64 / a.height as f64, 0.0],
                    [0.0, 0.0, 1.0],
                ])
            });
            (start, true)
        }
    };
    // SPEC_DEVIATION: ECC alone (too few feature matches) keeps dense OpenCV ECC at every level.
    // Reason: without reliable matches the start can be several pixels off and the frames can
    // differ strongly in blur; edge samples of the sharper frame then bias the sparse optimum,
    // while whole-frame ECC does not. This path is the exception, not the real stacks' path.
    let dense = AlignParams {
        sparse_from_level: None,
        ..*params
    };
    let params = if ecc_only { &dense } else { params };
    let (transform, ecc_converged, ecc_correlation) =
        match refine_with_correlation(a, b, &init, model, params, min_level) {
            Ok(r) => (r.transform, true, r.correlation),
            Err(e) if ecc_only => return Err(e),
            // The feature estimate is already a member of the model.
            Err(_) => (init, false, 0.0),
        };
    let (matches, inliers, inlier_ratio, rmse, coverage) = match &est {
        Some(e) => (e.matches, e.inliers, e.inlier_ratio, e.rmse, e.coverage),
        None => (m.matches.pairs.len(), 0, 0.0, f64::INFINITY, 0),
    };
    let (scale, rotation, _, _) = transform.decompose();
    let centre = transform.apply(Point::new(a.width as f64 / 2.0, a.height as f64 / 2.0));
    let shift = (centre.x - b.width as f64 / 2.0).hypot(centre.y - b.height as f64 / 2.0);
    Ok(PairResult {
        model,
        transform,
        matches,
        inliers,
        inlier_ratio,
        rmse,
        coverage,
        similarity_rmse,
        perspective_rmse,
        scale,
        rotation_deg: rotation.to_degrees(),
        translation: shift / (b.width as f64).hypot(b.height as f64),
        ecc_converged,
        ecc_correlation,
        ecc_only,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::FeatureDetector;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};
    use crate::testkit::synth::corner_error;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it.
    const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    fn truth() -> Transform {
        let centre = Transform::translation(320.0, 213.5);
        Transform::translation(2.0, -1.5)
            .compose(&centre)
            .compose(&Transform::similarity(1.012, 0.3f64.to_radians(), 0.0, 0.0))
            .compose(&centre.inverse())
    }

    fn planes(truth: &Transform, blur_b: f32) -> (Plane, Plane) {
        let scene = Scene::new(14);
        let a = FeatureDetector::luminance(&render(&scene, SIZE, &Transform::identity()));
        let b = FeatureDetector::luminance(&render(&scene, SIZE, truth));
        (a, b.gaussian_blur(blur_b))
    }

    #[test]
    fn align_pair_returns_transform_and_metrics() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = truth();
        let (a, b) = planes(&truth, 1.0);
        let r = align_pair(&a, &b, Model::Similarity).unwrap();
        assert!(corner_error(&r.transform, &truth, SIZE) <= 0.3);
        assert!(!r.ecc_only && r.ecc_converged && r.ecc_correlation > 0.9);
        assert_eq!(r.model, Model::Similarity);
        assert!(r.inliers >= MIN_INLIERS && r.inliers <= r.matches);
        assert!((r.inlier_ratio - r.inliers as f64 / r.matches as f64).abs() < 1e-12);
        assert!(r.rmse < 1.0 && r.coverage >= 8, "{} {}", r.rmse, r.coverage);
        assert!((r.scale - 1.012).abs() < 1e-3);
        assert!((r.rotation_deg - 0.3).abs() < 0.02);
        assert!(r.translation > 0.0 && r.translation < 0.03);
        // Similarity data: a homography explains it no better.
        let (s, p) = (r.similarity_rmse.unwrap(), r.perspective_rmse.unwrap());
        assert!(p <= s * 1.1 + 0.05, "similarity {s}, perspective {p}");
    }

    #[test]
    fn align_pair_falls_back_to_ecc_with_few_features() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = truth();
        // Frame b is blurred (sigma 12 px) until SIFT finds fewer than 12
        // inliers. The user ordered light tests: on this 640 px frame, the 32 px
        // sigma of the 2000 px version leaves ECC too little to converge on
        // (corner error 6 px), while 12 px still takes SIFT below 12 inliers
        // (7) and ECC alone recovers the pair (0.25 px, bound 1 px).
        let (a, b) = planes(&truth, 12.0);
        let r = align_pair(&a, &b, Model::Similarity).unwrap();
        assert!(r.ecc_only, "{} inliers", r.inliers);
        assert!(r.inliers < MIN_INLIERS);
        let err = corner_error(&r.transform, &truth, SIZE);
        assert!(err <= 1.0, "corner error {err}");
    }
}
