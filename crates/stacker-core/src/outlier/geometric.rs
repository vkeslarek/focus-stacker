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

    /// The metrics on the inlier set of `pair`: count, ratio, residual and spread.
    fn inlier_metrics(pair: &PairResult, out: &mut Vec<MetricValue>) {
        let inliers = if pair.inliers < INLIERS_EXCLUDE && !pair.ecc_converged {
            Level::Exclude
        } else if pair.inliers < INLIERS_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(Self::row(Metric::Inliers, pair.inliers as f64, inliers));
        let ratio = if pair.inlier_ratio < INLIER_RATIO_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(Self::row(Metric::InlierRatio, pair.inlier_ratio, ratio));
        if pair.rmse.is_finite() {
            let level = Level::above(pair.rmse, RMSE_SUSPECT, RMSE_EXCLUDE);
            out.push(Self::row(Metric::InlierRmse, pair.rmse, level));
        }
        let coverage = if pair.coverage < COVERAGE_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(Self::row(
            Metric::InlierCoverage,
            pair.coverage as f64,
            coverage,
        ));
    }

    /// The geometric rows of the threshold table, read from the pair's
    /// measurements. The inlier RMSE is left out when there are no inliers.
    pub fn of(pair: &PairResult) -> Vec<MetricValue> {
        let mut out = Vec::with_capacity(8);
        Self::inlier_metrics(pair, &mut out);
        let scale = Level::outside(pair.scale, SCALE_SUSPECT, SCALE_EXCLUDE);
        out.push(Self::row(Metric::Scale, pair.scale, scale));
        let rotation = Level::above(
            pair.rotation_degrees.abs(),
            ROTATION_SUSPECT_DEGREES,
            ROTATION_EXCLUDE_DEGREES,
        );
        out.push(Self::row(
            Metric::Rotation,
            pair.rotation_degrees.abs(),
            rotation,
        ));
        let translation = Level::above(pair.translation, TRANSLATION_SUSPECT, TRANSLATION_EXCLUDE);
        out.push(Self::row(
            Metric::Translation,
            pair.translation,
            translation,
        ));
        if let (Some(similarity), Some(perspective)) = (pair.similarity_rmse, pair.perspective_rmse)
            && similarity > 0.0
        {
            let gain = 1.0 - perspective / similarity;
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
        fn level_of(pair: &PairResult, metric: Metric) -> Option<Level> {
            GeometricMetrics::of(pair)
                .iter()
                .find(|value| value.metric == metric)
                .map(|value| value.level)
        }
    }

    /// Each geometric metric gets the level the threshold table gives at and next to its limits.
    #[test]
    fn geometric_levels_follow_threshold_table() {
        // (metric, edit giving Ok, edit giving Suspect, edit giving Exclude if the table has one)
        type Edit = fn(&mut PairResult);
        let cases: Vec<(Metric, Edit, Edit, Option<Edit>)> = vec![
            (
                Metric::Inliers,
                |pair| pair.inliers = 20,
                |pair| pair.inliers = 19,
                Some(|pair| {
                    pair.inliers = 7;
                    pair.ecc_converged = false;
                }),
            ),
            (
                Metric::InlierRatio,
                |pair| pair.inlier_ratio = 0.30,
                |pair| pair.inlier_ratio = 0.29,
                None,
            ),
            (
                Metric::InlierRmse,
                |pair| pair.rmse = 1.0,
                |pair| pair.rmse = 1.01,
                Some(|pair| pair.rmse = 2.01),
            ),
            (
                Metric::InlierCoverage,
                |pair| pair.coverage = 4,
                |pair| pair.coverage = 3,
                None,
            ),
            (
                Metric::Scale,
                |pair| pair.scale = 1.03,
                |pair| pair.scale = 1.04,
                Some(|pair| pair.scale = 1.12),
            ),
            (
                Metric::Rotation,
                |pair| pair.rotation_degrees = -0.5,
                |pair| pair.rotation_degrees = -0.6,
                Some(|pair| pair.rotation_degrees = -5.1),
            ),
            (
                Metric::Translation,
                |pair| pair.translation = 0.03,
                |pair| pair.translation = 0.031,
                Some(|pair| pair.translation = 0.101),
            ),
            (
                Metric::PerspectiveGain,
                |pair| pair.perspective_rmse = Some(0.22),
                |pair| pair.perspective_rmse = Some(0.20),
                None,
            ),
        ];
        for (metric, ok, suspect, exclude) in cases {
            let mut pair = Pairs::clean();
            ok(&mut pair);
            assert_eq!(
                Pairs::level_of(&pair, metric),
                Some(Level::Ok),
                "{metric:?} ok"
            );
            let mut pair = Pairs::clean();
            suspect(&mut pair);
            assert_eq!(
                Pairs::level_of(&pair, metric),
                Some(Level::Suspect),
                "{metric:?}"
            );
            if let Some(exclude) = exclude {
                let mut pair = Pairs::clean();
                exclude(&mut pair);
                assert_eq!(
                    Pairs::level_of(&pair, metric),
                    Some(Level::Exclude),
                    "{metric:?}"
                );
            }
        }
        // Few inliers are only Suspect when ECC converged, Exclude when it did not.
        let mut pair = Pairs::clean();
        pair.inliers = 5;
        assert_eq!(
            Pairs::level_of(&pair, Metric::Inliers),
            Some(Level::Suspect)
        );
        // A clean pair is Ok everywhere; without inliers the RMSE row is absent.
        assert!(
            GeometricMetrics::of(&Pairs::clean())
                .iter()
                .all(|value| value.level == Level::Ok)
        );
        let mut pair = Pairs::clean();
        pair.inliers = 0;
        pair.rmse = f64::INFINITY;
        assert_eq!(Pairs::level_of(&pair, Metric::InlierRmse), None);
    }
}
