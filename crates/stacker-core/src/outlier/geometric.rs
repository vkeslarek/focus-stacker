//! Geometric outlier metrics of one aligned pair.

use super::limits::*;
use super::{Level, Metric, MetricValue};
use crate::align::pair::PairResult;

fn value(metric: Metric, value: f64, level: Level) -> MetricValue {
    MetricValue {
        metric,
        value: value as f32,
        level,
    }
}

/// Level for a value that is bad when it falls outside `(lo, hi)` ranges.
fn outside(v: f64, suspect: (f64, f64), exclude: (f64, f64)) -> Level {
    if v < exclude.0 || v > exclude.1 {
        Level::Exclude
    } else if v < suspect.0 || v > suspect.1 {
        Level::Suspect
    } else {
        Level::Ok
    }
}

/// Level for a value that is bad when it grows past `suspect` / `exclude`.
fn above(v: f64, suspect: f64, exclude: f64) -> Level {
    if v > exclude {
        Level::Exclude
    } else if v > suspect {
        Level::Suspect
    } else {
        Level::Ok
    }
}

/// The geometric rows of the threshold table, read from the pair's
/// measurements. The inlier RMSE is left out when there are no inliers.
pub fn geometric(p: &PairResult) -> Vec<MetricValue> {
    let mut out = Vec::with_capacity(8);
    let inliers = if p.inliers < INLIERS_EXCLUDE && !p.ecc_converged {
        Level::Exclude
    } else if p.inliers < INLIERS_SUSPECT {
        Level::Suspect
    } else {
        Level::Ok
    };
    out.push(value(Metric::Inliers, p.inliers as f64, inliers));
    let ratio = if p.inlier_ratio < INLIER_RATIO_SUSPECT {
        Level::Suspect
    } else {
        Level::Ok
    };
    out.push(value(Metric::InlierRatio, p.inlier_ratio, ratio));
    if p.rmse.is_finite() {
        let level = above(p.rmse, RMSE_SUSPECT, RMSE_EXCLUDE);
        out.push(value(Metric::InlierRmse, p.rmse, level));
    }
    let coverage = if p.coverage < COVERAGE_SUSPECT {
        Level::Suspect
    } else {
        Level::Ok
    };
    out.push(value(Metric::InlierCoverage, p.coverage as f64, coverage));
    let scale = outside(p.scale, SCALE_SUSPECT, SCALE_EXCLUDE);
    out.push(value(Metric::Scale, p.scale, scale));
    let rotation = above(
        p.rotation_deg.abs(),
        ROTATION_SUSPECT_DEG,
        ROTATION_EXCLUDE_DEG,
    );
    out.push(value(Metric::Rotation, p.rotation_deg.abs(), rotation));
    let translation = above(p.translation, TRANSLATION_SUSPECT, TRANSLATION_EXCLUDE);
    out.push(value(Metric::Translation, p.translation, translation));
    if let (Some(sim), Some(persp)) = (p.similarity_rmse, p.perspective_rmse)
        && sim > 0.0
    {
        let gain = 1.0 - persp / sim;
        let level = if gain > PERSPECTIVE_GAIN_SUSPECT {
            Level::Suspect
        } else {
            Level::Ok
        };
        out.push(value(Metric::PerspectiveGain, gain, level));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::{Model, Transform};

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
            rotation_deg: 0.1,
            translation: 0.005,
            ecc_converged: true,
            ecc_correlation: 0.95,
            ecc_only: false,
        }
    }

    fn level_of(p: &PairResult, m: Metric) -> Option<Level> {
        geometric(p).iter().find(|v| v.metric == m).map(|v| v.level)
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
                |p| p.rotation_deg = -0.5,
                |p| p.rotation_deg = -0.6,
                Some(|p| p.rotation_deg = -5.1),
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
            let mut p = clean();
            ok(&mut p);
            assert_eq!(level_of(&p, metric), Some(Level::Ok), "{metric:?} ok");
            let mut p = clean();
            suspect(&mut p);
            assert_eq!(level_of(&p, metric), Some(Level::Suspect), "{metric:?}");
            if let Some(exclude) = exclude {
                let mut p = clean();
                exclude(&mut p);
                assert_eq!(level_of(&p, metric), Some(Level::Exclude), "{metric:?}");
            }
        }
        // Few inliers are only Suspect when ECC converged, Exclude when it did not.
        let mut p = clean();
        p.inliers = 5;
        assert_eq!(level_of(&p, Metric::Inliers), Some(Level::Suspect));
        // A clean pair is Ok everywhere; without inliers the RMSE row is absent.
        assert!(geometric(&clean()).iter().all(|v| v.level == Level::Ok));
        let mut p = clean();
        p.inliers = 0;
        p.rmse = f64::INFINITY;
        assert_eq!(level_of(&p, Metric::InlierRmse), None);
    }
}
