//! Auto mode: the simplest transform that explains the matches (A8).

use super::features::{Estimate, Matches, RobustEstimator};
use super::model::Model;
use crate::{Error, Result};

/// A model is kept when its error is within this factor of the perspective's.
const TOLERANCE: f64 = 1.10;

/// Fits scale+translation, similarity and perspective to the same matches and
/// keeps the lowest-degree model whose reprojection RMSE is at most 1.10 times
/// that of the perspective fit. Every RMSE is taken over the inliers of the
/// perspective fit, the best explanation of the data, so that models are
/// compared on one set of points rather than each on the points it happens to
/// accept. Reposition is never chosen.
pub fn choose_auto(m: &Matches) -> Result<(Model, Estimate)> {
    let perspective = RobustEstimator::estimate(Model::Perspective, m).ok();
    let mut simple = Vec::new();
    for model in [Model::ScaleTranslation, Model::Similarity] {
        if let Ok(e) = RobustEstimator::estimate(model, m) {
            simple.push(e);
        }
    }
    let Some(perspective) = perspective else {
        // Too few matches for a homography: the richer of the simple fits.
        return simple
            .pop()
            .map(|e| (e.model, e))
            .ok_or_else(|| Error::Invalid("too few matches to choose a transform".into()));
    };
    let limit =
        TOLERANCE * RobustEstimator::rmse_on(&perspective.transform, &m.pairs, &perspective.mask);
    for e in simple {
        if RobustEstimator::rmse_on(&e.transform, &m.pairs, &perspective.mask) <= limit {
            return Ok((e.model, e));
        }
    }
    Ok((Model::Perspective, perspective))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::{FeatureDetector, FeatureMatcher};
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it
    // and the perspective terms, in 1/px, grow by the same ratio.
    const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    fn about_centre(t: Transform) -> Transform {
        let c = Transform::translation(320.0, 213.5);
        c.compose(&t).compose(&c.inverse())
    }

    fn chosen(t: &Transform) -> Model {
        let scene = Scene::new(33);
        let a = FeatureDetector::luminance(&render(&scene, SIZE, &Transform::identity()));
        let b = FeatureDetector::luminance(&render(&scene, SIZE, t));
        let m = FeatureMatcher::match_features(&a, &b).unwrap();
        choose_auto(&m).unwrap().0
    }

    #[test]
    fn auto_picks_scale_translation_for_pure_breathing() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let t = Transform::translation(4.0, -2.5)
            .compose(&about_centre(Transform::similarity(1.04, 0.0, 0.0, 0.0)));
        assert_eq!(chosen(&t), Model::ScaleTranslation);
    }

    #[test]
    fn auto_picks_similarity_when_rotation_present() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let t = Transform::translation(4.0, -2.5).compose(&about_centre(Transform::similarity(
            1.02,
            1.0f64.to_radians(),
            0.0,
            0.0,
        )));
        assert_eq!(chosen(&t), Model::Similarity);
    }

    #[test]
    fn auto_picks_perspective_only_when_it_explains_the_data() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        // A genuine homography: the scale changes by about 10% across the frame.
        let h = about_centre(Transform([
            [1.0, 0.02, 1.3],
            [-0.01, 1.0, -1.0],
            [2.5e-4, 1.6e-4, 1.0],
        ]));
        assert_eq!(chosen(&h), Model::Perspective);
    }
}
