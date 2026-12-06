//! Geometric outlier metrics of one aligned pair.

use super::limits::*;
use super::{Level, Metric, MetricValue};
use crate::align::pair::PairResult;

/// The geometric rows of the threshold table, read from one pair's measurements.
pub struct GeometricMetrics;

impl GeometricMetrics {
    /// One metric row: `value` narrowed to `f32`, with the level it was given.
    fn row(metric: Metric, value: f64, level: Level) -> MetricValue {
        MetricValue {
            metric,
            value: value as f32,
            level,
        }
    }

    /// The geometric rows of the threshold table, read from the pair's
    /// measurements. The inlier RMSE is left out when there are no inliers.
    pub fn of(p: &PairResult) -> Vec<MetricValue> {
        let mut out = Vec::with_capacity(8);
        let inliers = if p.inliers < INLIERS_EXCLUDE && !p.ecc_converged {
            Level::Exclude
        } else if p.inliers < INLIERS_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(Self::row(Metric::Inliers, p.inliers as f64, inliers));
        let ratio = if p.inlier_ratio < INLIER_RATIO_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(Self::row(Metric::InlierRatio, p.inlier_ratio, ratio));
        if p.rmse.is_finite() {
            let level = Level::above(p.rmse, RMSE_SUSPECT, RMSE_EXCLUDE);
            out.push(Self::row(Metric::InlierRmse, p.rmse, level));
        }
        let coverage = if p.coverage < COVERAGE_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(Self::row(
            Metric::InlierCoverage,
            p.coverage as f64,
            coverage,
        ));
        let scale = Level::outside(p.scale, SCALE_SUSPECT, SCALE_EXCLUDE);
        out.push(Self::row(Metric::Scale, p.scale, scale));
        let rotation = Level::above(
            p.rotation_degrees.abs(),
            ROTATION_SUSPECT_DEG,
            ROTATION_EXCLUDE_DEG,
        );
        out.push(Self::row(
            Metric::Rotation,
            p.rotation_degrees.abs(),
            rotation,
        ));
        let translation = Level::above(p.translation, TRANSLATION_SUSPECT, TRANSLATION_EXCLUDE);
        out.push(Self::row(Metric::Translation, p.translation, translation));
        if let (Some(sim), Some(persp)) = (p.similarity_rmse, p.perspective_rmse)
            && sim > 0.0
        {
            let gain = 1.0 - persp / sim;
            let level = if gain > PERSPECTIVE_GAIN_SUSPECT {
                Level::Suspect
            } else {
                Level::Ok
            };
            out.push(Self::row(Metric::PerspectiveGain, gain, level));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::{Model, Transform};

    /// The pairs the threshold tests start from.
    struct Pairs;

    impl Pairs {
        /// A pair that is `Ok` on every row.
        fn clean() -> PairResult {
            PairResult {
                model: Model::Similarity,
                transform: Transform::identity(),
                matches: 400,
                inliers: 300,
                inlier_ratio: 0.75,
                rmse: 0.3,
                coverage: 12,
                similarity_rmse: Some(0.3),
                perspective_rmse: Some(0.28),
                scale: 1.0,
                rotation_degrees: 0.1,
                translation: 0.005,
                ecc_converged: true,
                ecc_correlation: 0.95,
                ecc_only: false,
            }
        }

        /// The level of the row for `metric`, or `None` when the pair has no such row.
        fn level_of(p: &PairResult, m: Metric) -> Option<Level> {
            GeometricMetrics::of(p)
                .iter()
                .find(|v| v.metric == m)
                .map(|v| v.level)
        }
    }

    #[test]
    fn geometric_levels_follow_threshold_table() {
        // (metric, edit giving Ok, edit giving Suspect, edit giving Exclude if the table has one)
        type Edit = fn(&mut PairResult);
        let cases: Vec<(Metric, Edit, Edit, Option<Edit>)> = vec![
            (
                Metric::Inliers,
                |p| p.inliers = 20,
                |p| p.inliers = 19,
                Some(|p| {
                    p.inliers = 7;
                    p.ecc_converged = false;
                }),
            ),
            (
                Metric::InlierRatio,
                |p| p.inlier_ratio = 0.30,
                |p| p.inlier_ratio = 0.29,
                None,
            ),
            (
                Metric::InlierRmse,
                |p| p.rmse = 1.0,
                |p| p.rmse = 1.01,
                Some(|p| p.rmse = 2.01),
            ),
            (
                Metric::InlierCoverage,
                |p| p.coverage = 4,
                |p| p.coverage = 3,
                None,
            ),
            (
                Metric::Scale,
                |p| p.scale = 1.03,
                |p| p.scale = 1.04,
                Some(|p| p.scale = 1.12),
            ),
            (
                Metric::Rotation,
                |p| p.rotation_degrees = -0.5,
                |p| p.rotation_degrees = -0.6,
                Some(|p| p.rotation_degrees = -5.1),
            ),
            (
                Metric::Translation,
                |p| p.translation = 0.03,
                |p| p.translation = 0.031,
                Some(|p| p.translation = 0.101),
            ),
            (
                Metric::PerspectiveGain,
                |p| p.perspective_rmse = Some(0.22),
                |p| p.perspective_rmse = Some(0.20),
                None,
            ),
        ];
        for (metric, ok, suspect, exclude) in cases {
            let mut p = Pairs::clean();
            ok(&mut p);
            assert_eq!(
                Pairs::level_of(&p, metric),
                Some(Level::Ok),
                "{metric:?} ok"
            );
            let mut p = Pairs::clean();
            suspect(&mut p);
            assert_eq!(
                Pairs::level_of(&p, metric),
                Some(Level::Suspect),
                "{metric:?}"
            );
            if let Some(exclude) = exclude {
                let mut p = Pairs::clean();
                exclude(&mut p);
                assert_eq!(
                    Pairs::level_of(&p, metric),
                    Some(Level::Exclude),
                    "{metric:?}"
                );
            }
        }
        // Few inliers are only Suspect when ECC converged, Exclude when it did not.
        let mut p = Pairs::clean();
        p.inliers = 5;
        assert_eq!(Pairs::level_of(&p, Metric::Inliers), Some(Level::Suspect));
        // A clean pair is Ok everywhere; without inliers the RMSE row is absent.
        assert!(
            GeometricMetrics::of(&Pairs::clean())
                .iter()
                .all(|v| v.level == Level::Ok)
        );
        let mut p = Pairs::clean();
        p.inliers = 0;
        p.rmse = f64::INFINITY;
        assert_eq!(Pairs::level_of(&p, Metric::InlierRmse), None);
    }
}
