//! Outlier detection: classifies every frame of a group as included,
//! suspect or excluded from geometric, photometric and per-tile metrics.

use crate::align::model::{Model, Point, Transform, TransformMode};
use crate::align::pair::PairResult;
use crate::align::{WorkRes, align_link, work_plane};
use crate::image::Plane;
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, EventSink, Progress};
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

/// What the analysis reports while it runs.
#[derive(Clone, Debug)]
pub enum AnalysisEvent {
    /// One more frame has been compared with its neighbours.
    Progress(Progress),
    /// The finished analysis; sent by the job that runs [`analyze_group`].
    Done(GroupAnalysis),
}

#[derive(Clone, Debug)]
pub struct FrameAnalysis {
    pub class: FrameClass,
    /// The metric values that decided the class; empty for included frames.
    pub deciding: Vec<MetricValue>,
    /// The decoder's message when the frame could not be decoded.
    pub decode_error: Option<String>,
}

#[derive(Clone, Debug)]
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
    let mut metrics = geometric::geometric(pair);
    metrics.extend(photometric::photometric(a, &aligned));
    metrics.extend(tiles::tile_residuals(a, &aligned)?);
    Ok(metrics)
}

/// The window of decoded planes and the links measured so far.
struct Analysis<'a> {
    sources: &'a [&'a dyn FrameSource],
    planes: Vec<Option<Plane>>,
    errors: Vec<Option<String>>,
    links: HashMap<(usize, usize), LinkMetrics>,
    /// The transform of the last neighbour link, the start for ECC alone.
    prior: Option<Transform>,
    cancel: &'a CancelToken,
}

impl Analysis<'_> {
    fn decode(&mut self, k: usize) -> Result<()> {
        if self.planes[k].is_some() || self.errors[k].is_some() {
            return Ok(());
        }
        self.cancel.check()?;
        match work_plane(self.sources[k], WorkRes::Analysis) {
            Ok(p) => self.planes[k] = Some(p),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(e) => self.errors[k] = Some(e.to_string()),
        }
        Ok(())
    }

    /// Measures the link (i, j) unless it is known or a frame is undecodable.
    fn measure(&mut self, i: usize, j: usize) -> Result<()> {
        if self.links.contains_key(&(i, j)) {
            return Ok(());
        }
        let (Some(a), Some(b)) = (&self.planes[i], &self.planes[j]) else {
            return Ok(());
        };
        self.cancel.check()?;
        let metrics = match align_link(
            a,
            b,
            TransformMode::Similarity,
            self.prior.as_ref(),
            &AlignParams::default(),
            0,
        ) {
            Ok(pair) => {
                if j == i + 1 && pair.model == Model::Similarity {
                    self.prior = Some(pair.transform);
                }
                link_metrics(a, b, &pair)?
            }
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            Err(_) => vec![MetricValue {
                metric: Metric::AlignmentFailed,
                value: 1.0,
                level: Level::Exclude,
            }],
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

    /// A link that is missing (undecodable frame) or bad needs bridging.
    fn blocked(&self, i: usize, j: usize) -> bool {
        self.links
            .get(&(i, j))
            .is_none_or(|l| l.metrics.iter().any(|m| m.level == Level::Exclude))
    }
}

/// Classifies every frame of a group.
///
/// Frames are compared at analysis resolution (half-size decode, long side
/// reduced to 2000 px) with Similarity alignment. Neighbour links are always
/// measured; a link that skips one or two frames is measured only where a
/// neighbour link on the way is bad, which is where the chain needs it to
/// bridge a bad frame (design.md "Attribution"). A frame that fails to
/// decode is `Excluded` with the decoder's message.
pub fn analyze_group(
    sources: &[&dyn FrameSource],
    sink: &dyn EventSink<AnalysisEvent>,
    cancel: &CancelToken,
) -> Result<GroupAnalysis> {
    // SPEC_DEVIATION: analyze_group runs its own windowed loop instead of calling `align_stack`.
    // Reason: `align_stack` reports only neighbour links and links of span 2 stay inside it, while
    // attribution needs the metrics of links up to span 3, and only where a neighbour link is bad.
    let n = sources.len();
    let mut st = Analysis {
        sources,
        planes: (0..n).map(|_| None).collect(),
        errors: vec![None; n],
        links: HashMap::new(),
        prior: None,
        cancel,
    };
    for k in 0..n {
        for j in k..(k + MAX_SPAN + 1).min(n) {
            st.decode(j)?;
        }
        let last = (k + MAX_SPAN).min(n - 1);
        // Neighbour links of the window, so that bridging can be decided.
        for i in k..last {
            st.measure(i, i + 1)?;
        }
        for j in k + 2..=last {
            if (k..j).any(|i| st.blocked(i, i + 1)) {
                st.measure(k, j)?;
            }
        }
        if k > 0 {
            st.planes[k - 1] = None;
        }
        sink.send(AnalysisEvent::Progress(Progress::new(k + 1, n)));
    }

    // Classify the decodable frames; undecodable ones have no links.
    let decodable: Vec<usize> = (0..n).filter(|&k| st.errors[k].is_none()).collect();
    let compact: HashMap<usize, usize> =
        decodable.iter().enumerate().map(|(c, &k)| (k, c)).collect();
    let mut links: Vec<LinkMetrics> = st.links.into_values().collect();
    links.sort_by_key(|l| (l.from, l.to));
    let compacted: Vec<LinkMetrics> = links
        .iter()
        .map(|l| LinkMetrics {
            from: compact[&l.from],
            to: compact[&l.to],
            metrics: l.metrics.clone(),
        })
        .collect();
    let verdicts = classify(&compacted, decodable.len());
    let frames = (0..n)
        .map(|k| match (&st.errors[k], compact.get(&k)) {
            (Some(message), _) => FrameAnalysis {
                class: FrameClass::Excluded,
                deciding: Vec::new(),
                decode_error: Some(message.clone()),
            },
            (None, Some(&c)) => FrameAnalysis {
                class: verdicts[c].class,
                deciding: verdicts[c].deciding.clone(),
                decode_error: None,
            },
            (None, None) => unreachable!("a frame without an error is decodable"),
        })
        .collect();
    Ok(GroupAnalysis { frames, links })
}
