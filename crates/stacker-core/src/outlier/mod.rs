//! Outlier detection: classifies every frame of a group as included,
//! suspect or excluded from geometric, photometric and per-tile metrics.

use crate::align::model::{Model, Point, Transform, TransformMode};
use crate::align::pair::PairResult;
use crate::align::{ANALYSIS_LONG_SIDE, GroupAlignment, StackAligner};
use crate::image::Plane;
use crate::io::cache::FrameCache;
use crate::jobs::{CancelToken, Progress};
use crate::stack::settings::AlignParameters;
use crate::{Error, Result};
use classify::{FrameClass, FrameClassifier, LinkMetrics, MAXIMUM_SPAN};
use rayon::prelude::*;
use std::collections::HashMap;

pub mod classify;
pub mod geometric;
pub mod photometric;
pub mod tiles;

/// How bad one metric value is.
/// How bad one metric value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The value is fine.
    Ok,
    /// The value is doubtful; the user should look.
    Suspect,
    /// The value is bad enough to leave the frame out.
    Exclude,
}

impl Level {
    /// The level of a value that is bad when it falls outside the `(low, high)` ranges.
    pub(crate) fn outside(value: f64, suspect: (f64, f64), exclude: (f64, f64)) -> Level {
        if value < exclude.0 || value > exclude.1 {
            Level::Exclude
        } else if value < suspect.0 || value > suspect.1 {
            Level::Suspect
        } else {
            Level::Ok
        }
    }

    /// The level of a value that is bad when it grows past `suspect` or `exclude`.
    pub(crate) fn above(value: f64, suspect: f64, exclude: f64) -> Level {
        if value > exclude {
            Level::Exclude
        } else if value > suspect {
            Level::Suspect
        } else {
            Level::Ok
        }
    }

    /// The level of a value that is bad when it shrinks below `suspect` or `exclude`.
    pub(crate) fn below(value: f64, suspect: f64, exclude: f64) -> Level {
        if value < exclude {
            Level::Exclude
        } else if value < suspect {
            Level::Suspect
        } else {
            Level::Ok
        }
    }
}

/// What a [`MetricValue`] measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    /// The number of matches that agree with the alignment.
    Inliers,
    /// The share of matches that agree with the alignment.
    InlierRatio,
    /// The reprojection error of the inliers, in pixels.
    InlierRmse,
    /// The cells of the 4 x 4 grid that hold an inlier.
    InlierCoverage,
    /// The scale between the two frames.
    Scale,
    /// The rotation between the two frames, in degrees.
    Rotation,
    /// The shift of the centre as a fraction of the diagonal.
    Translation,
    /// How much a homography lowers the error against a similarity.
    PerspectiveGain,
    /// The correlation of the blurred frames, which ignores focus.
    Zncc,
    /// The correlation of the gradient orientations of the two frames.
    GradientOrientation,
    /// The median residual displacement of the tiles, in pixels.
    TileMedianResidual,
    /// The share of tiles displaced beyond the residual limit.
    TileOutlierFraction,
    /// Share of the measured tiles in the largest group of neighbouring
    /// tiles that moved the same way.
    TileCoherentCluster,
    /// The pair could not be aligned at all; the value is 1.
    AlignmentFailed,
}

impl Metric {
    /// The long name of the metric, with its unit.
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
            Metric::TileCoherentCluster => "coherent displaced cluster (fraction of tiles)",
            Metric::AlignmentFailed => "alignment failed",
        }
    }
}

impl Metric {
    /// The two-word name a frame row shows next to the value (AD-014).
    pub fn short_label(self) -> &'static str {
        match self {
            Metric::Inliers => "matches",
            Metric::InlierRatio => "match ratio",
            Metric::InlierRmse => "residual",
            Metric::InlierCoverage => "overlap",
            Metric::Scale => "scale",
            Metric::Rotation => "rotation",
            Metric::Translation => "shift",
            Metric::PerspectiveGain => "perspective",
            Metric::Zncc => "scene match",
            Metric::GradientOrientation => "edge match",
            Metric::TileMedianResidual => "local motion",
            Metric::TileOutlierFraction => "moved area",
            Metric::TileCoherentCluster => "moved region",
            Metric::AlignmentFailed => "alignment",
        }
    }

    /// What the metric going wrong means, in plain words.
    fn plain_reason(self) -> &'static str {
        match self {
            Metric::AlignmentFailed => "Could not be aligned",
            Metric::Inliers | Metric::InlierRatio | Metric::InlierCoverage => {
                "Too few shared details to align"
            }
            Metric::InlierRmse => "Does not line up with its neighbours",
            Metric::Scale => "Zoom changed between shots",
            Metric::Rotation => "Camera rotated between shots",
            Metric::Translation => "Camera moved between shots",
            Metric::PerspectiveGain => "Perspective changed between shots",
            Metric::Zncc | Metric::GradientOrientation => "Does not match the scene",
            Metric::TileMedianResidual
            | Metric::TileOutlierFraction
            | Metric::TileCoherentCluster => "Subject moved in part of the frame",
        }
    }
}

/// One measured value and the level its threshold gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricValue {
    /// What was measured.
    pub metric: Metric,
    /// The measured value.
    pub value: f32,
    /// The level the value reached.
    pub level: Level,
}

/// Starting thresholds of design.md "outlier", pixels at the 2000 px working
/// width. They are the only place the geometric levels come from.
pub mod limits {
    /// Fewer inliers than this make a pair suspect.
    pub const INLIERS_SUSPECT: usize = 20;
    /// Fewer inliers than this, with no ECC convergence, exclude a pair.
    pub const INLIERS_EXCLUDE: usize = 8;
    /// An inlier ratio below this makes a pair suspect.
    pub const INLIER_RATIO_SUSPECT: f64 = 0.30;
    /// A reprojection error above this, in pixels, makes a pair suspect.
    pub const RMSE_SUSPECT: f64 = 1.0;
    /// A reprojection error above this, in pixels, excludes a pair.
    pub const RMSE_EXCLUDE: f64 = 2.0;
    /// Fewer inlier cells than this make a pair suspect.
    pub const COVERAGE_SUSPECT: usize = 4;
    /// A scale outside this range makes a pair suspect.
    pub const SCALE_SUSPECT: (f64, f64) = (0.97, 1.03);
    /// A scale outside this range excludes a pair.
    pub const SCALE_EXCLUDE: (f64, f64) = (0.90, 1.11);
    /// A rotation above this, in degrees, makes a pair suspect.
    pub const ROTATION_SUSPECT_DEGREES: f64 = 0.5;
    /// A rotation above this, in degrees, excludes a pair.
    pub const ROTATION_EXCLUDE_DEGREES: f64 = 5.0;
    /// A shift above this fraction of the diagonal makes a pair suspect.
    pub const TRANSLATION_SUSPECT: f64 = 0.03;
    /// A shift above this fraction of the diagonal excludes a pair.
    pub const TRANSLATION_EXCLUDE: f64 = 0.10;
    /// A perspective gain above this makes a pair suspect.
    pub const PERSPECTIVE_GAIN_SUSPECT: f64 = 0.30;
    /// A correlation below this makes a pair suspect.
    pub const ZNCC_SUSPECT: f64 = 0.97;
    /// A correlation below this excludes a pair.
    pub const ZNCC_EXCLUDE: f64 = 0.90;
    /// A gradient orientation correlation below this makes a pair suspect.
    pub const ORIENTATION_SUSPECT: f64 = 0.85;
    /// A gradient orientation correlation below this excludes a pair.
    pub const ORIENTATION_EXCLUDE: f64 = 0.60;
    // SPEC_DEVIATION: tile constants differ from design.md. Tile residuals
    // are gated by the phase-correlation response (`TILE_RESPONSE_MINIMUM`): on
    // real focus brackets a tile that is sharp in one frame and defocused in
    // the other yields a false peak of 30 to 80 px with a low response. With
    // the gate, all 49 neighbour links of IMG1/IMG3 have no gated tile above
    // 6 px and a median of at most 2.15 px (analysis plane, 2000 px wide),
    // while a region displaced 40 px at full resolution (about 13 px at the
    // analysis plane) is still measured at about 12 px.
    // Scattered tiles above the limit are defocus noise (the fraction alone
    // only reaches Suspect); a moved object is one coherent cluster of tiles.
    // Largest coherent cluster, share of measured tiles: clean real links at
    // most 0.028 (IMG2 9811 -> 9812), synthetic 10% displaced region 0.066,
    // real IMG_9769 (a different shot) 0.091, real injected region 0.155 to
    // 0.184; 0.04 keeps 0.012 and 0.026 of margin.
    /// A median tile residual above this, in pixels, makes a pair suspect.
    pub const TILE_MEDIAN_SUSPECT: f64 = 3.0;
    /// A median tile residual above this, in pixels, excludes a pair.
    pub const TILE_MEDIAN_EXCLUDE: f64 = 6.0;
    /// A tile counts as displaced above this residual, in pixels.
    pub const TILE_RESIDUAL_LIMIT: f64 = 6.0;
    /// Tiles whose phase-correlation response is below this are not measured.
    pub const TILE_RESPONSE_MINIMUM: f64 = 0.3;
    /// A share of displaced tiles above this makes a pair suspect.
    pub const TILE_FRACTION_SUSPECT: f64 = 0.04;
    /// A coherent cluster of displaced tiles above this share of the tiles makes a pair suspect.
    pub const TILE_CLUSTER_SUSPECT: f64 = 0.02;
    /// A coherent cluster of displaced tiles above this share of the tiles excludes a pair.
    pub const TILE_CLUSTER_EXCLUDE: f64 = 0.04;
    /// Mean squared gradient below which a tile has no texture to measure:
    /// real tiles without detail sit at 1e-6 to 4e-6, tiles with detail at
    /// 1e-5 and above.
    pub const TILE_TEXTURE_FLOOR: f32 = 1e-5;
}

/// The class of one frame and why.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameAnalysis {
    /// The class of the frame.
    pub class: FrameClass,
    /// The metric values that decided the class; empty for included frames.
    pub deciding: Vec<MetricValue>,
    /// The decoder's message when the frame could not be decoded.
    pub decode_error: Option<String>,
}

impl FrameAnalysis {
    /// Why the frame was flagged, from its worst deciding metric (the first
    /// of equal levels); empty for a frame nothing decided on. AD-014: no
    /// exposure or new-detail wording, only what the core measures.
    pub fn plain_reason(&self) -> String {
        if self.decode_error.is_some() {
            return "Could not be decoded".to_owned();
        }
        let mut worst: Option<&MetricValue> = None;
        for metric in &self.deciding {
            if worst.is_none_or(|current_worst| metric.level > current_worst.level) {
                worst = Some(metric);
            }
        }
        worst.map_or_else(String::new, |metric| {
            metric.metric.plain_reason().to_owned()
        })
    }
}

/// The classification of every frame of a group, with the links it was decided from.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupAnalysis {
    /// One entry per source, in order.
    pub frames: Vec<FrameAnalysis>,
    /// Every link that was measured, in the indices of the sources.
    pub links: Vec<LinkMetrics>,
}

/// The window of reduced planes and the links measured so far while a group
/// is classified (OUT-01, design.md "Pipeline order per group").
pub struct OutlierAnalysis<'a> {
    cache: &'a FrameCache,
    aligned: &'a GroupAlignment,
    planes: Vec<Option<Plane>>,
    links: HashMap<(usize, usize), LinkMetrics>,
    /// The transform of the last bridging link, the start for ECC alone.
    prior: Option<Transform>,
    cancel: &'a CancelToken,
}

impl OutlierAnalysis<'_> {
    /// `target` seen in the coordinates of a plane of `size`: pixel `p` of the result
    /// is `target` at `transform(p)` (`transform` maps the plane `size` to `target`), bilinear; NaN
    /// outside `target`.
    fn warp_to(size: &Plane, target: &Plane, transform: &Transform) -> Plane {
        let (width, height) = (size.width as usize, size.height as usize);
        let (target_width, target_height) = (target.width as usize, target.height as usize);
        let mut data = vec![f32::NAN; width * height];
        if width > 0 {
            data.par_chunks_mut(width).enumerate().for_each(|(y, row)| {
                for (x, out) in row.iter_mut().enumerate() {
                    let mapped = transform.apply(Point::new(x as f64 + 0.5, y as f64 + 0.5));
                    // Pixel centres sit at half-integer coordinates.
                    let (sample_x, sample_y) = (mapped.x - 0.5, mapped.y - 0.5);
                    if sample_x < 0.0
                        || sample_y < 0.0
                        || sample_x > (target_width - 1) as f64
                        || sample_y > (target_height - 1) as f64
                    {
                        continue;
                    }
                    let (x0, y0) = (sample_x.floor() as usize, sample_y.floor() as usize);
                    let (x1, y1) = (
                        (x0 + 1).min(target_width - 1),
                        (y0 + 1).min(target_height - 1),
                    );
                    let (fraction_x, fraction_y) =
                        ((sample_x - x0 as f64) as f32, (sample_y - y0 as f64) as f32);
                    let at = |x: usize, y: usize| target.data[y * target_width + x];
                    let top = at(x0, y0) * (1.0 - fraction_x) + at(x1, y0) * fraction_x;
                    let bottom = at(x0, y1) * (1.0 - fraction_x) + at(x1, y1) * fraction_x;
                    *out = top * (1.0 - fraction_y) + bottom * fraction_y;
                }
            });
        }
        Plane {
            width: size.width,
            height: size.height,
            data,
        }
    }

    /// The geometric, photometric and tile metrics of the link from `reference` to `target`
    /// whose measured pair is `pair`.
    fn link_metrics(
        reference: &Plane,
        target: &Plane,
        pair: &PairResult,
    ) -> Result<Vec<MetricValue>> {
        let aligned = Self::warp_to(reference, target, &pair.transform);
        let mut metrics = geometric::GeometricMetrics::of(pair);
        metrics.extend(photometric::PhotometricMetrics::of(reference, &aligned));
        metrics.extend(tiles::TileResiduals::of(reference, &aligned)?);
        Ok(metrics)
    }

    /// `transform`, a transform between planes of `from_full` and `to_full` pixels, for
    /// the same planes reduced to `from` and `to` pixels.
    fn rescaled(
        transform: &Transform,
        from: (&Plane, (u32, u32)),
        to: (&Plane, (u32, u32)),
    ) -> Transform {
        let scale = |plane: &Plane, full: (u32, u32)| {
            Transform([
                [plane.width as f64 / full.0 as f64, 0.0, 0.0],
                [0.0, plane.height as f64 / full.1 as f64, 0.0],
                [0.0, 0.0, 1.0],
            ])
        };
        scale(to.0, to.1)
            .compose(transform)
            .compose(&scale(from.0, from.1).inverse())
    }

    /// The reduced plane `index`, or an error when it was not loaded.
    fn plane(planes: &[Option<Plane>], index: usize) -> Result<&Plane> {
        planes[index]
            .as_ref()
            .ok_or_else(|| Error::Invalid(format!("plane {index} was not loaded")))
    }

    /// Reduces frame `frame` of the cache into its plane, unless it is loaded.
    fn load(&mut self, frame: usize) {
        if self.planes[frame].is_none() {
            self.planes[frame] = Some(self.cache.luma_reduced(frame, ANALYSIS_LONG_SIDE));
        }
    }

    /// The single exclude-level metric of a link that could not be aligned.
    fn failed() -> Vec<MetricValue> {
        vec![MetricValue {
            metric: Metric::AlignmentFailed,
            value: 1.0,
            level: Level::Exclude,
        }]
    }

    /// Measures the neighbour link (i, i + 1) from the alignment's own result:
    /// its transform, rescaled to the analysis planes.
    fn neighbour(&mut self, from: usize) -> Result<()> {
        if self.links.contains_key(&(from, from + 1)) {
            return Ok(());
        }
        self.cancel.check()?;
        let metrics = match &self.aligned.alignment.pairs[from] {
            Some(pair) => {
                let (reference, target) = (
                    Self::plane(&self.planes, from)?,
                    Self::plane(&self.planes, from + 1)?,
                );
                let sizes = &self.aligned.alignment.sizes;
                let mut at_scale = pair.clone();
                at_scale.transform = Self::rescaled(
                    &pair.transform,
                    (reference, (sizes[from].width, sizes[from].height)),
                    (target, (sizes[from + 1].width, sizes[from + 1].height)),
                );
                Self::link_metrics(reference, target, &at_scale)?
            }
            None => Self::failed(),
        };
        self.links.insert(
            (from, from + 1),
            LinkMetrics {
                from,
                to: from + 1,
                metrics,
            },
        );
        Ok(())
    }

    /// Measures a bridging link (i, j) at the analysis scale with Similarity,
    /// as a link the processing alignment did not need to compute.
    fn bridge(&mut self, from: usize, to: usize) -> Result<()> {
        if self.links.contains_key(&(from, to)) {
            return Ok(());
        }
        self.cancel.check()?;
        let (reference, target) = (
            Self::plane(&self.planes, from)?,
            Self::plane(&self.planes, to)?,
        );
        let metrics = match StackAligner::link(
            reference,
            target,
            TransformMode::Similarity,
            self.prior.as_ref(),
            &AlignParameters::default(),
            0,
        ) {
            Ok(pair) => {
                if pair.model == Model::Similarity {
                    self.prior = Some(pair.transform);
                }
                Self::link_metrics(reference, target, &pair)?
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(_) => Self::failed(),
        };
        self.links
            .insert((from, to), LinkMetrics { from, to, metrics });
        Ok(())
    }

    /// Whether the neighbour link `(i, j)` is missing or has an exclude-level metric.
    fn blocked(&self, from: usize, to: usize) -> bool {
        self.links.get(&(from, to)).is_none_or(|link| {
            link.metrics
                .iter()
                .any(|metric| metric.level == Level::Exclude)
        })
    }
}

impl<'a> OutlierAnalysis<'a> {
    /// Classifies every frame of a cache from the alignment that was computed for
    /// processing (OUT-01, design.md "Pipeline order per group").
    ///
    /// The metric families are those of the earlier analysis pass, measured at the
    /// analysis scale (2000 px long side) so the calibrated thresholds keep their
    /// meaning: each neighbour link uses the transform the alignment found,
    /// rescaled, on planes reduced from the cache. A link that skips one or two
    /// frames is measured only where a neighbour link on the way is bad, which is
    /// where the chain needs it to bridge a bad frame (design.md "Attribution").
    /// A frame the alignment could not reach has only failed links and is `Excluded`.
    pub fn run(
        cache: &'a FrameCache,
        aligned: &'a GroupAlignment,
        cancel: &'a CancelToken,
    ) -> Result<GroupAnalysis> {
        Self::run_reporting(cache, aligned, &|_| {}, cancel)
    }

    /// [`OutlierAnalysis::run`] that reports how many of the `n - 1` neighbour pairs
    /// are measured: once with 0 before the first, then after each (AD-009).
    pub fn run_reporting(
        cache: &'a FrameCache,
        aligned: &'a GroupAlignment,
        progress: &dyn Fn(Progress),
        cancel: &'a CancelToken,
    ) -> Result<GroupAnalysis> {
        let frame_count = cache.frame_count();
        progress(Progress::new(0, frame_count.saturating_sub(1)));
        let mut analysis = OutlierAnalysis {
            cache,
            aligned,
            planes: (0..frame_count).map(|_| None).collect(),
            links: HashMap::new(),
            prior: None,
            cancel,
        };
        analysis.measure_links(progress)?;
        Ok(analysis.finish())
    }

    /// Slides a window of `MAXIMUM_SPAN + 1` frames over the cache and measures the
    /// neighbour links in it, then the bridging links where a neighbour is bad.
    fn measure_links(&mut self, progress: &dyn Fn(Progress)) -> Result<()> {
        let frame_count = self.cache.frame_count();
        let pairs = frame_count.saturating_sub(1);
        let mut measured = 0;
        for frame in 0..frame_count {
            let last = (frame + MAXIMUM_SPAN).min(frame_count - 1);
            for far in frame..=last {
                self.load(far);
            }
            for near in frame..last {
                self.neighbour(near)?;
                // The window revisits earlier pairs; the count never falls back.
                if near + 1 > measured {
                    measured = near + 1;
                    progress(Progress::new(measured, pairs));
                }
            }
            for far in frame + 2..=last {
                if (frame..far).any(|near| self.blocked(near, near + 1)) {
                    self.bridge(frame, far)?;
                }
            }
            if frame > 0 {
                self.planes[frame - 1] = None;
            }
        }
        Ok(())
    }

    /// The classes of the frames decided by the links measured, with those links.
    fn finish(self) -> GroupAnalysis {
        let frame_count = self.cache.frame_count();
        let mut links: Vec<LinkMetrics> = self.links.into_values().collect();
        links.sort_by_key(|link| (link.from, link.to));
        let verdicts = FrameClassifier::classify(&links, frame_count);
        let frames = verdicts
            .into_iter()
            .map(|verdict| FrameAnalysis {
                class: verdict.class,
                deciding: verdict.deciding,
                decode_error: None,
            })
            .collect();
        GroupAnalysis { frames, links }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builders of the values and analyses the label tests use.
    struct Samples;

    impl Samples {
        /// A value of `metric` at `level`.
        fn value(metric: Metric, level: Level) -> MetricValue {
            MetricValue {
                metric,
                value: 0.5,
                level,
            }
        }

        /// A frame analysis of `class` decided by `deciding`.
        fn frame(class: FrameClass, deciding: Vec<MetricValue>) -> FrameAnalysis {
            FrameAnalysis {
                class,
                deciding,
                decode_error: None,
            }
        }
    }

    /// A plane that was not loaded is an error naming it, not a panic.
    #[test]
    fn a_missing_plane_is_an_error() {
        let planes: Vec<Option<Plane>> = vec![None];
        let error = OutlierAnalysis::plane(&planes, 0).unwrap_err();
        assert!(error.to_string().contains("plane 0"), "{error}");
    }

    /// Wizard AC 16 and AD-014: short labels for the core's metrics, and a
    /// plain reason from the deciding ones.
    #[test]
    fn metric_short_labels_and_plain_reasons() {
        assert_eq!(Metric::Zncc.short_label(), "scene match");
        assert_eq!(Metric::TileMedianResidual.short_label(), "local motion");
        assert_eq!(Metric::InlierRmse.short_label(), "residual");
        assert_eq!(Metric::InlierCoverage.short_label(), "overlap");

        let failed = Samples::frame(
            FrameClass::Excluded,
            vec![Samples::value(Metric::AlignmentFailed, Level::Exclude)],
        );
        assert_eq!(failed.plain_reason(), "Could not be aligned");

        let scene = Samples::frame(
            FrameClass::Excluded,
            vec![Samples::value(Metric::Zncc, Level::Exclude)],
        );
        assert_eq!(scene.plain_reason(), "Does not match the scene");

        let moved = Samples::frame(
            FrameClass::Suspect,
            vec![Samples::value(Metric::TileCoherentCluster, Level::Suspect)],
        );
        assert_eq!(moved.plain_reason(), "Subject moved in part of the frame");

        // The worst level decides, not the first listed.
        let mixed = Samples::frame(
            FrameClass::Excluded,
            vec![
                Samples::value(Metric::TileOutlierFraction, Level::Suspect),
                Samples::value(Metric::Zncc, Level::Exclude),
            ],
        );
        assert_eq!(mixed.plain_reason(), "Does not match the scene");

        let undecoded = FrameAnalysis {
            class: FrameClass::Excluded,
            deciding: Vec::new(),
            decode_error: Some("bad header".to_owned()),
        };
        assert_eq!(undecoded.plain_reason(), "Could not be decoded");
        assert_eq!(
            Samples::frame(FrameClass::Included, vec![]).plain_reason(),
            ""
        );

        // AD-014: every metric has a label and a reason, none about exposure
        // or new detail.
        for metric in [
            Metric::Inliers,
            Metric::InlierRatio,
            Metric::InlierRmse,
            Metric::InlierCoverage,
            Metric::Scale,
            Metric::Rotation,
            Metric::Translation,
            Metric::PerspectiveGain,
            Metric::Zncc,
            Metric::GradientOrientation,
            Metric::TileMedianResidual,
            Metric::TileOutlierFraction,
            Metric::TileCoherentCluster,
            Metric::AlignmentFailed,
        ] {
            let reason = metric.plain_reason().to_lowercase();
            assert!(!metric.short_label().is_empty() && !reason.is_empty());
            assert!(!reason.contains("exposure") && !reason.contains("detail "));
        }
    }
}
