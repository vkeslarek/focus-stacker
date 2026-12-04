//! Outlier detection: classifies every frame of a group as included,
//! suspect or excluded from geometric, photometric and per-tile metrics.

pub mod classify;
pub mod geometric;
pub mod photometric;
pub mod tiles;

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
    TileMedianResidual,
    TileOutlierFraction,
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
            Metric::TileMedianResidual => "median tile residual (px)",
            Metric::TileOutlierFraction => "fraction of tiles displaced",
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
    pub const TILE_MEDIAN_SUSPECT: f64 = 0.33;
    pub const TILE_MEDIAN_EXCLUDE: f64 = 1.0;
    /// A tile counts as displaced above this residual, in pixels.
    pub const TILE_RESIDUAL_LIMIT: f64 = 0.67;
    pub const TILE_FRACTION_SUSPECT: f64 = 0.05;
    // SPEC_DEVIATION: design.md starts this at 0.20.
    // Reason: a region of 10% of the area moved 40 px puts 10.4% of the tiles
    // above the residual limit (measured with tile sizes of 1 to 3 cells: 10.4%
    // to 13.1%), so 0.20 can never exclude the frame of OUT-01 AC 3 and T41's
    // own test. 0.08 keeps the 10% case above the limit with margin.
    pub const TILE_FRACTION_EXCLUDE: f64 = 0.08;
    /// Mean squared gradient below which a tile has no texture to measure.
    pub const TILE_TEXTURE_FLOOR: f32 = 1e-4;
}
