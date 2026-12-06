//! Outlier detection: classifies every frame of a group as included,
//! suspect or excluded from geometric, photometric and per-tile metrics.

use crate::align::model::{Model, Point, Transform, TransformMode};
use crate::align::pair::PairResult;
use crate::align::{ANALYSIS_LONG_SIDE, GroupAlignment, StackAligner};
use crate::image::Plane;
use crate::io::cache::FrameCache;
use crate::jobs::{CancelToken, Progress};
use crate::stack::settings::AlignParams;
use crate::{Error, Result};
use classify::{FrameClass, LinkMetrics, MAX_SPAN, classify};
use rayon::prelude::*;
use std::collections::HashMap;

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
    /// Share of the measured tiles in the largest group of neighbouring
    /// tiles that moved the same way.
    TileCoherentCluster,
    /// The pair could not be aligned at all; the value is 1.
    AlignmentFailed,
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
    // SPEC_DEVIATION: tile constants differ from design.md. Tile residuals
    // are gated by the phase-correlation response (`TILE_RESPONSE_MIN`): on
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
    pub const TILE_MEDIAN_SUSPECT: f64 = 3.0;
    pub const TILE_MEDIAN_EXCLUDE: f64 = 6.0;
    /// A tile counts as displaced above this residual, in pixels.
    pub const TILE_RESIDUAL_LIMIT: f64 = 6.0;
    /// Tiles whose phase-correlation response is below this are not measured.
    pub const TILE_RESPONSE_MIN: f64 = 0.3;
    pub const TILE_FRACTION_SUSPECT: f64 = 0.04;
    pub const TILE_CLUSTER_SUSPECT: f64 = 0.02;
    pub const TILE_CLUSTER_EXCLUDE: f64 = 0.04;
    /// Mean squared gradient below which a tile has no texture to measure:
    /// real tiles without detail sit at 1e-6 to 4e-6, tiles with detail at
    /// 1e-5 and above.
    pub const TILE_TEXTURE_FLOOR: f32 = 1e-5;
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameAnalysis {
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
        for m in &self.deciding {
            if worst.is_none_or(|w| m.level > w.level) {
                worst = Some(m);
            }
        }
        worst.map_or_else(String::new, |m| m.metric.plain_reason().to_owned())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroupAnalysis {
    /// One entry per source, in order.
    pub frames: Vec<FrameAnalysis>,
    /// Every link that was measured, in the indices of the sources.
    pub links: Vec<LinkMetrics>,
}

/// `b` seen in the coordinates of a plane of `size`: pixel `p` of the result
/// is `b` at `t(p)` (`t` maps `a` to `b`), bilinear; NaN outside `b`.
fn warp_to(size: &Plane, b: &Plane, t: &Transform) -> Plane {
    let (w, h) = (size.width as usize, size.height as usize);
    let (bw, bh) = (b.width as usize, b.height as usize);
    let mut data = vec![f32::NAN; w * h];
    if w > 0 {
        data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, out) in row.iter_mut().enumerate() {
                let s = t.apply(Point::new(x as f64 + 0.5, y as f64 + 0.5));
                // Pixel centres sit at half-integer coordinates.
                let (u, v) = (s.x - 0.5, s.y - 0.5);
                if u < 0.0 || v < 0.0 || u > (bw - 1) as f64 || v > (bh - 1) as f64 {
                    continue;
                }
                let (x0, y0) = (u.floor() as usize, v.floor() as usize);
                let (x1, y1) = ((x0 + 1).min(bw - 1), (y0 + 1).min(bh - 1));
                let (fx, fy) = ((u - x0 as f64) as f32, (v - y0 as f64) as f32);
                let at = |x: usize, y: usize| b.data[y * bw + x];
                let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
                let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
                *out = top * (1.0 - fy) + bottom * fy;
            }
        });
    }
    Plane {
        width: size.width,
        height: size.height,
        data,
    }
}

fn link_metrics(a: &Plane, b: &Plane, pair: &PairResult) -> Result<Vec<MetricValue>> {
    let aligned = warp_to(a, b, &pair.transform);
    let mut metrics = geometric::GeometricMetrics::of(pair);
    metrics.extend(photometric::PhotometricMetrics::of(a, &aligned));
    metrics.extend(tiles::TileResiduals::of(a, &aligned)?);
    Ok(metrics)
}

/// `t`, a transform between planes of `from_full` and `to_full` pixels, for
/// the same planes reduced to `from` and `to` pixels.
fn rescaled(t: &Transform, from: (&Plane, (u32, u32)), to: (&Plane, (u32, u32))) -> Transform {
    let scale = |p: &Plane, full: (u32, u32)| {
        Transform([
            [p.width as f64 / full.0 as f64, 0.0, 0.0],
            [0.0, p.height as f64 / full.1 as f64, 0.0],
            [0.0, 0.0, 1.0],
        ])
    };
    scale(to.0, to.1)
        .compose(t)
        .compose(&scale(from.0, from.1).inverse())
}

/// The window of reduced planes and the links measured so far, for
/// [`classify_aligned`].
struct AlignedAnalysis<'a> {
    cache: &'a FrameCache,
    aligned: &'a GroupAlignment,
    planes: Vec<Option<Plane>>,
    links: HashMap<(usize, usize), LinkMetrics>,
    /// The transform of the last bridging link, the start for ECC alone.
    prior: Option<Transform>,
    cancel: &'a CancelToken,
}

impl AlignedAnalysis<'_> {
    fn load(&mut self, k: usize) {
        if self.planes[k].is_none() {
            self.planes[k] = Some(self.cache.luma_reduced(k, ANALYSIS_LONG_SIDE));
        }
    }

    fn failed() -> Vec<MetricValue> {
        vec![MetricValue {
            metric: Metric::AlignmentFailed,
            value: 1.0,
            level: Level::Exclude,
        }]
    }

    /// Measures the neighbour link (i, i + 1) from the alignment's own result:
    /// its transform, rescaled to the analysis planes.
    fn neighbour(&mut self, i: usize) -> Result<()> {
        if self.links.contains_key(&(i, i + 1)) {
            return Ok(());
        }
        self.cancel.check()?;
        let metrics = match &self.aligned.alignment.pairs[i] {
            Some(pair) => {
                let (a, b) = (
                    self.planes[i].as_ref().expect("loaded"),
                    self.planes[i + 1].as_ref().expect("loaded"),
                );
                let sizes = &self.aligned.alignment.sizes;
                let mut at_scale = pair.clone();
                at_scale.transform = rescaled(
                    &pair.transform,
                    (a, (sizes[i].width, sizes[i].height)),
                    (b, (sizes[i + 1].width, sizes[i + 1].height)),
                );
                link_metrics(a, b, &at_scale)?
            }
            None => Self::failed(),
        };
        self.links.insert(
            (i, i + 1),
            LinkMetrics {
                from: i,
                to: i + 1,
                metrics,
            },
        );
        Ok(())
    }

    /// Measures a bridging link (i, j) at the analysis scale with Similarity,
    /// as a link the processing alignment did not need to compute.
    fn bridge(&mut self, i: usize, j: usize) -> Result<()> {
        if self.links.contains_key(&(i, j)) {
            return Ok(());
        }
        self.cancel.check()?;
        let (a, b) = (
            self.planes[i].as_ref().expect("loaded"),
            self.planes[j].as_ref().expect("loaded"),
        );
        let metrics = match StackAligner::link(
            a,
            b,
            TransformMode::Similarity,
            self.prior.as_ref(),
            &AlignParams::default(),
            0,
        ) {
            Ok(pair) => {
                if pair.model == Model::Similarity {
                    self.prior = Some(pair.transform);
                }
                link_metrics(a, b, &pair)?
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(_) => Self::failed(),
        };
        self.links.insert(
            (i, j),
            LinkMetrics {
                from: i,
                to: j,
                metrics,
            },
        );
        Ok(())
    }

    fn blocked(&self, i: usize, j: usize) -> bool {
        self.links
            .get(&(i, j))
            .is_none_or(|l| l.metrics.iter().any(|m| m.level == Level::Exclude))
    }
}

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
pub fn classify_aligned(
    cache: &FrameCache,
    aligned: &GroupAlignment,
    cancel: &CancelToken,
) -> Result<GroupAnalysis> {
    classify_aligned_reporting(cache, aligned, &|_| {}, cancel)
}

/// [`classify_aligned`] that reports how many of the `n - 1` neighbour pairs
/// are measured: once with 0 before the first, then after each (AD-009).
pub fn classify_aligned_reporting(
    cache: &FrameCache,
    aligned: &GroupAlignment,
    progress: &dyn Fn(Progress),
    cancel: &CancelToken,
) -> Result<GroupAnalysis> {
    let n = cache.len();
    let pairs = n.saturating_sub(1);
    progress(Progress::new(0, pairs));
    let mut measured = 0;
    let mut st = AlignedAnalysis {
        cache,
        aligned,
        planes: (0..n).map(|_| None).collect(),
        links: HashMap::new(),
        prior: None,
        cancel,
    };
    for k in 0..n {
        let last = (k + MAX_SPAN).min(n - 1);
        for j in k..=last {
            st.load(j);
        }
        for i in k..last {
            st.neighbour(i)?;
            // The window revisits earlier pairs; the count never falls back.
            if i + 1 > measured {
                measured = i + 1;
                progress(Progress::new(measured, pairs));
            }
        }
        for j in k + 2..=last {
            if (k..j).any(|i| st.blocked(i, i + 1)) {
                st.bridge(k, j)?;
            }
        }
        if k > 0 {
            st.planes[k - 1] = None;
        }
    }
    let mut links: Vec<LinkMetrics> = st.links.into_values().collect();
    links.sort_by_key(|l| (l.from, l.to));
    let verdicts = classify(&links, n);
    let frames = verdicts
        .into_iter()
        .map(|v| FrameAnalysis {
            class: v.class,
            deciding: v.deciding,
            decode_error: None,
        })
        .collect();
    Ok(GroupAnalysis { frames, links })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(metric: Metric, level: Level) -> MetricValue {
        MetricValue {
            metric,
            value: 0.5,
            level,
        }
    }

    fn frame(class: FrameClass, deciding: Vec<MetricValue>) -> FrameAnalysis {
        FrameAnalysis {
            class,
            deciding,
            decode_error: None,
        }
    }

    /// Wizard AC 16 and AD-014: short labels for the core's metrics, and a
    /// plain reason from the deciding ones.
    #[test]
    fn metric_short_labels_and_plain_reasons() {
        assert_eq!(Metric::Zncc.short_label(), "scene match");
        assert_eq!(Metric::TileMedianResidual.short_label(), "local motion");
        assert_eq!(Metric::InlierRmse.short_label(), "residual");
        assert_eq!(Metric::InlierCoverage.short_label(), "overlap");

        let failed = frame(
            FrameClass::Excluded,
            vec![value(Metric::AlignmentFailed, Level::Exclude)],
        );
        assert_eq!(failed.plain_reason(), "Could not be aligned");

        let scene = frame(
            FrameClass::Excluded,
            vec![value(Metric::Zncc, Level::Exclude)],
        );
        assert_eq!(scene.plain_reason(), "Does not match the scene");

        let moved = frame(
            FrameClass::Suspect,
            vec![value(Metric::TileCoherentCluster, Level::Suspect)],
        );
        assert_eq!(moved.plain_reason(), "Subject moved in part of the frame");

        // The worst level decides, not the first listed.
        let mixed = frame(
            FrameClass::Excluded,
            vec![
                value(Metric::TileOutlierFraction, Level::Suspect),
                value(Metric::Zncc, Level::Exclude),
            ],
        );
        assert_eq!(mixed.plain_reason(), "Does not match the scene");

        let undecoded = FrameAnalysis {
            class: FrameClass::Excluded,
            deciding: Vec::new(),
            decode_error: Some("bad header".to_owned()),
        };
        assert_eq!(undecoded.plain_reason(), "Could not be decoded");
        assert_eq!(frame(FrameClass::Included, vec![]).plain_reason(), "");

        // AD-014: every metric has a label and a reason, none about exposure
        // or new detail.
        for m in [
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
            let reason = m.plain_reason().to_lowercase();
            assert!(!m.short_label().is_empty() && !reason.is_empty());
            assert!(!reason.contains("exposure") && !reason.contains("detail "));
        }
    }
}
