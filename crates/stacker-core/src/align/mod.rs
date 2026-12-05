//! Geometric alignment of the frames of a stack.

pub mod auto;
pub mod chain;
pub mod crop;
pub mod features;
pub mod model;
pub mod pair;
pub mod refine;
pub mod resample;
pub mod sparse;

use crate::image::{Plane, Rect, Size};
use crate::io::cache::FrameCache;
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::stack::settings::{AlignParams, SkipLinks};
use crate::{Error, Result};
use chain::{ChainSolver, Link};
use model::{Model, Transform, TransformMode};
use pair::{PairAligner, PairMatches, PairResult};
use rayon::prelude::*;

/// Resolution the planes are aligned at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkRes {
    /// Half-size decode, long side reduced to 2000 px (A16).
    Analysis,
    /// Full decode; features at 2000 px, the ECC pyramid ends at full resolution.
    Full,
}

/// Long side of the analysis planes.
pub(crate) const ANALYSIS_LONG_SIDE: u32 = 2000;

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
    let plane = features::FeatureDetector::luminance(&image);
    drop(image);
    let long = plane.width.max(plane.height);
    if res == WorkRes::Analysis && long > ANALYSIS_LONG_SIDE {
        let f = ANALYSIS_LONG_SIDE as f64 / long as f64;
        return Ok(plane.resize_area(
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
    let m = PairMatches::of(a, b)?;
    let model = match model_of(mode) {
        Some(model) => model,
        // Too few matches to choose: ECC alone, with the richer simple model.
        None => auto::AutoModelChoice::choose(&m.matches)
            .map(|(model, _)| model)
            .unwrap_or(Model::Similarity),
    };
    PairAligner::align_matched(a, b, &m, model, prior, params, min_level)
}

/// Whether the skip link (k, k + 2) is computed: always, or as a bridge when
/// the neighbour link (k, k + 1) or (k - 1, k) failed.
fn skip_needed(skip: SkipLinks, k: usize, neighbour_failed: &[bool]) -> bool {
    skip == SkipLinks::Always || neighbour_failed[k] || (k > 0 && neighbour_failed[k - 1])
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
    let planes = DecodedPlanes { sources, res };
    let skip = if res == WorkRes::Analysis {
        SkipLinks::Always
    } else {
        params.skip_links
    };
    let aligned = align_planes(&planes, mode, skip, params, sink, cancel)?;
    if let Some(&k) = aligned.unreached.first() {
        return Err(unreached_error(k, sources[k].name(), &aligned.why));
    }
    Ok(aligned.alignment)
}

/// Where the planes to align come from.
trait PlaneSource: Sync {
    fn len(&self) -> usize;
    fn plane(&self, k: usize) -> Result<Plane>;
}

/// Frames decoded on demand (the file-based entry points).
struct DecodedPlanes<'a> {
    sources: &'a [&'a dyn FrameSource],
    res: WorkRes,
}

impl PlaneSource for DecodedPlanes<'_> {
    fn len(&self) -> usize {
        self.sources.len()
    }

    fn plane(&self, k: usize) -> Result<Plane> {
        work_plane(self.sources[k], self.res)
    }
}

/// Full-resolution luminance read from the frame cache: nothing is decoded.
struct CachePlanes<'a>(&'a FrameCache);

impl PlaneSource for CachePlanes<'_> {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn plane(&self, k: usize) -> Result<Plane> {
        Ok(self.0.luma_plane(k))
    }
}

pub(crate) fn unreached_error(k: usize, name: &str, why: &Option<String>) -> Error {
    let why = why.as_ref().map(|e| format!(": {e}")).unwrap_or_default();
    Error::Invalid(format!(
        "frame {k} ({name}) could not be aligned to the others{why}"
    ))
}

/// An alignment with what the pipeline needs to go on from it.
#[derive(Clone, Debug)]
pub struct GroupAlignment {
    pub alignment: Alignment,
    /// Every link that was measured, in frame indices.
    pub links: Vec<Link>,
    /// Frames no link connects to the reference's group: their transform is the
    /// identity and they take no part in the crop.
    pub unreached: Vec<usize>,
    /// The error of the last link that failed, for messages.
    pub why: Option<String>,
}

/// Aligns the frames of a cache at full resolution, reading the luminance
/// planes from it. A frame that no link reaches is reported in `unreached`
/// instead of failing the alignment, so the pipeline can leave it out.
pub fn align_cached(
    cache: &FrameCache,
    mode: TransformMode,
    params: &AlignParams,
    sink: &dyn EventSink<Progress>,
    cancel: &CancelToken,
) -> Result<GroupAlignment> {
    align_planes(
        &CachePlanes(cache),
        mode,
        params.skip_links,
        params,
        sink,
        cancel,
    )
}

fn align_planes(
    src: &dyn PlaneSource,
    mode: TransformMode,
    skip: SkipLinks,
    params: &AlignParams,
    sink: &dyn EventSink<Progress>,
    cancel: &CancelToken,
) -> Result<GroupAlignment> {
    let n = src.len();
    if n == 0 {
        return Err(Error::Invalid("no frames to align".into()));
    }
    let threads = std::thread::available_parallelism().map_or(1, |t| t.get());
    // Links run `parallel_links` at a time; the pool is wider so that the
    // reductions inside a link use the whole machine.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads((params.parallel_links as usize).max(threads))
        .build()
        .map_err(|e| Error::Invalid(format!("cannot start the alignment threads: {e}")))?;
    let batch = params.parallel_links as usize;
    let mut planes: Vec<Option<Plane>> = (0..n).map(|_| None).collect();
    let mut sizes = Vec::with_capacity(n);
    let mut links: Vec<Link> = Vec::new();
    let mut pairs: Vec<Option<PairResult>> = Vec::new();
    let mut prior: Option<Transform> = None;
    let mut unreachable = None;
    let mut neighbour_failed = vec![false; n];
    let mut first = 0;
    while first < n {
        cancel.check()?;
        let last = (first + batch).min(n);
        let reach = (last + 2).min(n);
        // Decode what the batch's links touch, in parallel.
        let missing: Vec<usize> = (first..reach).filter(|&j| planes[j].is_none()).collect();
        let decoded: Vec<Result<Plane>> =
            pool.install(|| missing.par_iter().map(|&j| src.plane(j)).collect());
        for (j, plane) in missing.into_iter().zip(decoded) {
            planes[j] = Some(plane?);
        }
        let plane = |j: usize| planes[j].as_ref().expect("decoded above");
        for k in first..last {
            let a = plane(k);
            sizes.push(Size {
                width: a.width,
                height: a.height,
            });
        }
        // The next batch's frames decode while this batch's links run.
        let ahead = (reach..(last + batch + 2).min(n)).collect::<Vec<usize>>();
        let (body, fetched) = std::thread::scope(|scope| {
            let fetch = scope.spawn(|| {
                ahead
                    .iter()
                    .map(|&j| src.plane(j).map(|p| (j, p)))
                    .collect::<Result<Vec<_>>>()
            });
            let body = (|| -> Result<()> {
                let start_prior = prior;
                let neighbours: Vec<usize> = (first..last).filter(|&k| k + 1 < n).collect();
                let mut near: Vec<Result<PairResult>> = pool.install(|| {
                    neighbours
                        .par_iter()
                        .map(|&k| {
                            cancel.check()?;
                            align_link(
                                plane(k),
                                plane(k + 1),
                                mode,
                                start_prior.as_ref(),
                                params,
                                0,
                            )
                        })
                        .collect()
                });
                // A link that fell back to ECC alone starts from the latest neighbour
                // result before it; where that differs from the prior it ran with, run
                // it again in order, so the outcome does not depend on `parallel_links`.
                let mut prior_after = Vec::with_capacity(neighbours.len());
                for (i, &k) in neighbours.iter().enumerate() {
                    let needs_prior = match &near[i] {
                        Ok(r) => r.ecc_only,
                        Err(Error::Cancelled) => return Err(Error::Cancelled),
                        Err(_) => true,
                    };
                    if needs_prior && start_prior != prior {
                        cancel.check()?;
                        near[i] =
                            align_link(plane(k), plane(k + 1), mode, prior.as_ref(), params, 0);
                    }
                    if let Ok(r) = &near[i] {
                        prior = Some(r.transform);
                    }
                    prior_after.push(prior);
                    neighbour_failed[k] = near[i].is_err();
                }
                // Skip links (k, k + 2): every one, or only those that bridge a failed
                // neighbour link.
                let skipping: Vec<usize> = neighbours
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|&(_, k)| k + 2 < n && skip_needed(skip, k, &neighbour_failed))
                    .map(|(i, _)| i)
                    .collect();
                let mut far: Vec<Option<Result<PairResult>>> =
                    (0..neighbours.len()).map(|_| None).collect();
                let done: Vec<(usize, Result<PairResult>)> = pool.install(|| {
                    skipping
                        .par_iter()
                        .map(|&i| {
                            let k = neighbours[i];
                            let r = cancel.check().and_then(|()| {
                                let floor = params.skip_link_min_level;
                                let (a, b) = (plane(k), plane(k + 2));
                                align_link(a, b, mode, prior_after[i].as_ref(), params, floor)
                            });
                            (i, r)
                        })
                        .collect()
                });
                for (i, r) in done {
                    far[i] = Some(r);
                }
                for (i, &k) in neighbours.iter().enumerate() {
                    let results = [
                        (
                            k + 1,
                            Some(std::mem::replace(&mut near[i], Err(Error::Cancelled))),
                        ),
                        (k + 2, far[i].take()),
                    ];
                    for (j, result) in results {
                        let Some(result) = result else { continue };
                        let result = match result {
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
                        }
                        if j == k + 1 {
                            pairs.push(result);
                        }
                    }
                }
                Ok(())
            })();
            (body, fetch.join().expect("decoding thread"))
        });
        body?;
        for (j, p) in fetched? {
            planes[j] = Some(p);
        }
        for (k, slot) in planes.iter_mut().enumerate().take(last).skip(first) {
            *slot = None;
            sink.send(Progress::new(k + 1, n));
            // A sink that cancels stops the batch at once, not after its last frame.
            cancel.check()?;
        }
        first = last;
    }
    let solution = ChainSolver::solve(&links, &sizes)?;
    let mut transforms = Vec::with_capacity(n);
    let mut unreached = Vec::new();
    for (k, t) in solution.transforms.iter().enumerate() {
        match t {
            Some(t) => transforms.push(*t),
            None => {
                transforms.push(Transform::identity());
                unreached.push(k);
            }
        }
    }
    let frames: Vec<(Size, Transform)> = (0..n)
        .filter(|k| !unreached.contains(k))
        .map(|k| (sizes[k], transforms[k]))
        .collect();
    let crop = crop::CommonCrop::of(&frames, sizes[solution.reference])?;
    Ok(GroupAlignment {
        alignment: Alignment {
            reference: solution.reference,
            transforms,
            sizes,
            crop,
            pairs,
        },
        links,
        unreached,
        why: unreachable.map(|e| e.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_neighbour_link_is_bridged_by_a_skip_link_on_failure() {
        // Neighbour links 0-1, 1-2 ok; 2-3 failed; 3-4 ok.
        let failed = [false, false, true, false, false];
        let bridged: Vec<usize> = (0..3)
            .filter(|&k| skip_needed(SkipLinks::OnFailure, k, &failed))
            .collect();
        // 2-4 bridges the failed 2-3; so does 3-5, one frame further.
        assert_eq!(bridged, vec![2]);
        assert!(skip_needed(SkipLinks::OnFailure, 3, &failed));
        assert!(!skip_needed(SkipLinks::OnFailure, 0, &failed));
        for k in 0..5 {
            assert!(skip_needed(SkipLinks::Always, k, &failed));
        }
        assert!(!(0..5).any(|k| skip_needed(SkipLinks::OnFailure, k, &[false; 5])));
    }
}
