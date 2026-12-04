//! Outlier detection: classifies every frame of a group as included,
//! suspect or excluded from geometric, photometric and per-tile metrics.

pub mod geometric;
pub mod photometric;

/// How bad one metric value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Suspect,
    Exclude,
}

/// What a [`MetricValue`] measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Inliers,
    InlierRatio,
    InlierRmse,
    InlierCoverage,
    Scale,
    Rotation,
    Translation,
    PerspectiveGain,
    Zncc,
    GradientOrientation,
}

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Metric::Inliers => "inliers",
            Metric::InlierRatio => "inlier ratio",
            Metric::InlierRmse => "inlier RMSE (px)",
            Metric::InlierCoverage => "inlier coverage (cells)",
            Metric::Scale => "relative scale",
            Metric::Rotation => "rotation (deg)",
            Metric::Translation => "translation (fraction of diagonal)",
            Metric::PerspectiveGain => "perspective RMSE gain",
            Metric::Zncc => "low-pass ZNCC",
            Metric::GradientOrientation => "gradient orientation correlation",
        }
    }
}

/// One measured value and the level its threshold gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricValue {
    pub metric: Metric,
    pub value: f32,
    pub level: Level,
}

/// Starting thresholds of design.md "outlier", pixels at the 2000 px working
/// width. They are the only place the geometric levels come from.
pub mod limits {
    pub const INLIERS_SUSPECT: usize = 20;
    pub const INLIERS_EXCLUDE: usize = 8;
    pub const INLIER_RATIO_SUSPECT: f64 = 0.30;
    pub const RMSE_SUSPECT: f64 = 1.0;
    pub const RMSE_EXCLUDE: f64 = 2.0;
    pub const COVERAGE_SUSPECT: usize = 4;
    pub const SCALE_SUSPECT: (f64, f64) = (0.97, 1.03);
    pub const SCALE_EXCLUDE: (f64, f64) = (0.90, 1.11);
    pub const ROTATION_SUSPECT_DEG: f64 = 0.5;
    pub const ROTATION_EXCLUDE_DEG: f64 = 5.0;
    pub const TRANSLATION_SUSPECT: f64 = 0.03;
    pub const TRANSLATION_EXCLUDE: f64 = 0.10;
    pub const PERSPECTIVE_GAIN_SUSPECT: f64 = 0.30;
    pub const ZNCC_SUSPECT: f64 = 0.97;
    pub const ZNCC_EXCLUDE: f64 = 0.90;
    pub const ORIENTATION_SUSPECT: f64 = 0.85;
    pub const ORIENTATION_EXCLUDE: f64 = 0.60;
}
