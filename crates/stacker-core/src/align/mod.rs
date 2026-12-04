//! Geometric alignment of the frames of a stack.

pub mod auto;
pub mod chain;
pub mod crop;
pub mod features;
pub mod model;
pub mod pair;
pub mod refine;
pub mod resample;

use crate::filter::resize_area;
use crate::image::{Plane, Rect, Size};
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::stack::settings::AlignParams;
use crate::{Error, Result};
use chain::{Link, solve_chain};
use model::{Model, Transform, TransformMode};
use pair::{PairResult, align_matched, pair_matches};

/// Resolution the planes are aligned at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkRes {
    /// Half-size decode, long side reduced to 2000 px (A16).
    Analysis,
    /// Full decode; features at 2000 px, the ECC pyramid ends at full resolution.
    Full,
}

/// Long side of the analysis planes.
const ANALYSIS_LONG_SIDE: u32 = 2000;

/// All coordinates are those of the working-resolution planes: full-size
/// frames for [`WorkRes::Full`], reduced ones for [`WorkRes::Analysis`], where
/// `sizes` tells the pixel size each frame was aligned at.
#[derive(Clone, Debug)]
pub struct Alignment {
    /// The frame with the narrowest field of view.
    pub reference: usize,
    /// Per frame, reference to frame coordinates.
    pub transforms: Vec<Transform>,
    pub sizes: Vec<Size>,
    /// The region of the reference that every frame covers.
    pub crop: Rect,
    // SPEC_DEVIATION: one optional entry per neighbour link instead of a plain Vec.
    // Reason: a link whose pair failed to align is skipped by the chain solver
    // and the outlier detector needs to know which links exist; `pairs[k]` is
    // the link between frames k and k + 1 (one entry fewer than frames).
    pub pairs: Vec<Option<PairResult>>,
}

fn model_of(mode: TransformMode) -> Option<Model> {
    match mode {
        TransformMode::Auto => None,
        TransformMode::Reposition => Some(Model::Translation),
        TransformMode::ScaleTranslation => Some(Model::ScaleTranslation),
        TransformMode::Similarity => Some(Model::Similarity),
        TransformMode::Perspective => Some(Model::Perspective),
    }
}

pub(crate) fn work_plane(source: &dyn FrameSource, res: WorkRes) -> Result<Plane> {
    let image = source.decode(res == WorkRes::Analysis)?;
    let plane = features::luminance(&image);
    drop(image);
    let long = plane.width.max(plane.height);
    if res == WorkRes::Analysis && long > ANALYSIS_LONG_SIDE {
        let f = ANALYSIS_LONG_SIDE as f64 / long as f64;
        return Ok(resize_area(
            &plane,
            (plane.width as f64 * f).round() as u32,
            (plane.height as f64 * f).round() as u32,
        ));
    }
    Ok(plane)
}

pub(crate) fn align_link(
    a: &Plane,
    b: &Plane,
    mode: TransformMode,
    prior: Option<&Transform>,
    params: &AlignParams,
    min_level: u32,
) -> Result<PairResult> {
    let m = pair_matches(a, b)?;
    let model = match model_of(mode) {
        Some(model) => model,
        // Too few matches to choose: ECC alone, with the richer simple model.
        None => auto::choose_auto(&m.matches)
            .map(|(model, _)| model)
            .unwrap_or(Model::Similarity),
    };
    align_matched(a, b, &m, model, prior, params, min_level)
}

/// Aligns every frame to the narrowest-field-of-view reference.
///
/// Links join neighbours (k, k + 1) and skip frames (k, k + 2); only three
/// planes are alive at a time. A link that fails to align is left out and the
/// chain solver bridges it with the others; a frame no link reaches is an error.
pub fn align_stack(
    sources: &[&dyn FrameSource],
    mode: TransformMode,
    res: WorkRes,
    sink: &dyn EventSink<Progress>,
    cancel: &CancelToken,
) -> Result<Alignment> {
    align_stack_with(sources, mode, res, &AlignParams::default(), sink, cancel)
}

/// [`align_stack`] with the tuning of `params`.
pub fn align_stack_with(
    sources: &[&dyn FrameSource],
    mode: TransformMode,
    res: WorkRes,
    params: &AlignParams,
    sink: &dyn EventSink<Progress>,
    cancel: &CancelToken,
) -> Result<Alignment> {
    let n = sources.len();
    if n == 0 {
        return Err(Error::Invalid("no frames to align".into()));
    }
    let mut planes: Vec<Option<Plane>> = (0..n).map(|_| None).collect();
    let mut sizes = Vec::with_capacity(n);
    let mut links: Vec<Link> = Vec::new();
    let mut pairs: Vec<Option<PairResult>> = Vec::new();
    let mut prior: Option<Transform> = None;
    let mut unreachable = None;
    for k in 0..n {
        cancel.check()?;
        for j in k..(k + 3).min(n) {
            if planes[j].is_none() {
                planes[j] = Some(work_plane(sources[j], res)?);
            }
        }
        let a = planes[k].as_ref().expect("decoded above");
        sizes.push(Size {
            width: a.width,
            height: a.height,
        });
        for (j, b) in planes.iter().enumerate().take((k + 3).min(n)).skip(k + 1) {
            cancel.check()?;
            let b = b.as_ref().expect("decoded above");
            let result = match align_link(a, b, mode, prior.as_ref(), params, 0) {
                Ok(r) => Some(r),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(e) => {
                    unreachable = Some(e);
                    None
                }
            };
            if let Some(r) = &result {
                links.push(Link {
                    from: k,
                    to: j,
                    transform: r.transform,
                });
                if j == k + 1 {
                    prior = Some(r.transform);
                }
            }
            if j == k + 1 {
                pairs.push(result);
            }
        }
        planes[k] = None;
        sink.send(Progress::new(k + 1, n));
    }
    let solution = solve_chain(&links, &sizes)?;
    let mut transforms = Vec::with_capacity(n);
    for (k, t) in solution.transforms.iter().enumerate() {
        match t {
            Some(t) => transforms.push(*t),
            None => {
                let why = unreachable.map(|e| format!(": {e}")).unwrap_or_default();
                return Err(Error::Invalid(format!(
                    "frame {k} ({}) could not be aligned to the others{why}",
                    sources[k].name()
                )));
            }
        }
    }
    let frames: Vec<(Size, Transform)> = sizes
        .iter()
        .copied()
        .zip(transforms.iter().copied())
        .collect();
    let crop = crop::common_crop(&frames, sizes[solution.reference])?;
    Ok(Alignment {
        reference: solution.reference,
        transforms,
        sizes,
        crop,
        pairs,
    })
}
