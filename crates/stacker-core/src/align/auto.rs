//! Auto mode: the simplest transform that explains the matches (A8).

use super::features::{Estimate, Matches, RobustEstimator};
use super::model::Model;
use crate::{Error, Result};

/// A model is kept when its error is within this factor of the perspective's.
const TOLERANCE: f64 = 1.10;

/// Chooses the transform model of a frame pair in Auto mode.
pub struct AutoModelChoice;

impl AutoModelChoice {
    /// Fits scale+translation, similarity and perspective to the same matches and
    /// keeps the lowest-degree model whose reprojection RMSE is at most 1.10 times
    /// that of the perspective fit. Every RMSE is taken over the inliers of the
    /// perspective fit, the best explanation of the data, so that models are
    /// compared on one set of points rather than each on the points it happens to
    /// accept. Reposition is never chosen.
    pub fn choose(matches: &Matches) -> Result<(Model, Estimate)> {
        let perspective = RobustEstimator::estimate(Model::Perspective, matches).ok();
        let mut simple = Vec::new();
        for model in [Model::ScaleTranslation, Model::Similarity] {
            if let Ok(estimate) = RobustEstimator::estimate(model, matches) {
                simple.push(estimate);
            }
        }
        let Some(perspective) = perspective else {
            // Too few matches for a homography: the richer of the simple fits.
            return simple
                .pop()
                .map(|estimate| (estimate.model, estimate))
                .ok_or_else(|| Error::Invalid("too few matches to choose a transform".into()));
        };
        let limit = TOLERANCE
            * RobustEstimator::rmse_on(&perspective.transform, &matches.pairs, &perspective.mask);
        for estimate in simple {
            if RobustEstimator::rmse_on(&estimate.transform, &matches.pairs, &perspective.mask)
                <= limit
            {
                return Ok((estimate.model, estimate));
            }
        }
        Ok((Model::Perspective, perspective))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::{FeatureDetector, FeatureMatcher};
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::Scene;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it
    // and the perspective terms, in 1/px, grow by the same ratio.
    /// The frame size of the synthetic scenes of these tests.
    const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    /// The scenes the Auto tests choose a model for.
    struct AutoScenes;

    impl AutoScenes {
        /// `transform` applied about the centre of the frame.
        fn about_centre(transform: Transform) -> Transform {
            let centre = Transform::translation(320.0, 213.5);
            centre.compose(&transform).compose(&centre.inverse())
        }

        /// The model Auto chooses for the scene seen under `transform`.
        fn chosen(transform: &Transform) -> Model {
            let scene = Scene::new(33);
            let first_features =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()));
            let second_features =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, transform));
            let matches =
                FeatureMatcher::match_features(&first_features, &second_features).unwrap();
            AutoModelChoice::choose(&matches).unwrap().0
        }
    }

    /// A pair that differs only by focus breathing (a scale and a shift) is fitted with scale and
    /// translation.
    #[test]
    fn auto_picks_scale_translation_for_pure_breathing() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let transform = Transform::translation(4.0, -2.5).compose(&AutoScenes::about_centre(
            Transform::similarity(1.04, 0.0, 0.0, 0.0),
        ));
        assert_eq!(AutoScenes::chosen(&transform), Model::ScaleTranslation);
    }

    /// A pair with a rotation is fitted with a similarity.
    #[test]
    fn auto_picks_similarity_when_rotation_present() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let transform = Transform::translation(4.0, -2.5).compose(&AutoScenes::about_centre(
            Transform::similarity(1.02, 1.0f64.to_radians(), 0.0, 0.0),
        ));
        assert_eq!(AutoScenes::chosen(&transform), Model::Similarity);
    }

    /// Auto picks perspective only when the data demands perspective.
    #[test]
    fn auto_picks_perspective_only_when_the_data_demands_perspective() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        // A genuine homography: the scale changes by about 10% across the frame.
        let homography = AutoScenes::about_centre(Transform([
            [1.0, 0.02, 1.3],
            [-0.01, 1.0, -1.0],
            [2.5e-4, 1.6e-4, 1.0],
        ]));
        assert_eq!(AutoScenes::chosen(&homography), Model::Perspective);
    }
}
