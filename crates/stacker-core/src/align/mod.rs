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

use crate::image::{Plane, Rectangle, Size};
use crate::io::cache::FrameCache;
use crate::io::source::FrameSource;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::stack::settings::{AlignParameters, SkipLinks};
use crate::{Error, Result};
use chain::{ChainSolver, Link};
use model::{Model, Transform, TransformMode};
use pair::{PairAligner, PairMatches, PairResult};
use rayon::prelude::*;

/// Resolution the planes are aligned at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkResolution {
    /// Half-size decode, long side reduced to 2000 px (A16).
    Analysis,
    /// Full decode; features at 2000 px, the ECC pyramid ends at full resolution.
    Full,
}

/// Long side of the analysis planes.
pub(crate) const ANALYSIS_LONG_SIDE: u32 = 2000;

/// All coordinates are those of the working-resolution planes: full-size
/// frames for [`WorkResolution::Full`], reduced ones for [`WorkResolution::Analysis`], where
/// `sizes` tells the pixel size each frame was aligned at.
#[derive(Clone, Debug)]
pub struct Alignment {
    /// The frame with the narrowest field of view.
    pub reference: usize,
    /// Per frame, reference to frame coordinates.
    pub transforms: Vec<Transform>,
    /// The pixel size each frame was aligned at.
    pub sizes: Vec<Size>,
    /// The region of the reference that every frame covers.
    pub crop: Rectangle,
    // SPEC_DEVIATION: one optional entry per neighbour link instead of a plain Vec.
    // Reason: a link whose pair failed to align is skipped by the chain solver
    // and the outlier detector needs to know which links exist; `pairs[k]` is
    // the link between frames k and k + 1 (one entry fewer than frames).
    /// The measurement of each neighbour link, `None` where the link failed.
    pub pairs: Vec<Option<PairResult>>,
}

/// Aligns the frames of a stack: features, pairs, the chain, the crop.
pub struct StackAligner;

impl StackAligner {
    /// The model a mode asks for; `None` for Auto, which the matches decide.
    fn model_of(mode: TransformMode) -> Option<Model> {
        match mode {
            TransformMode::Auto => None,
            TransformMode::Reposition => Some(Model::Translation),
            TransformMode::ScaleTranslation => Some(Model::ScaleTranslation),
            TransformMode::Similarity => Some(Model::Similarity),
            TransformMode::Perspective => Some(Model::Perspective),
        }
    }

    /// The luminance plane of `source` at the working resolution `resolution`.
    pub(crate) fn work_plane(
        source: &dyn FrameSource,
        resolution: WorkResolution,
    ) -> Result<Plane> {
        let image = source.decode(resolution == WorkResolution::Analysis)?;
        let plane = features::FeatureDetector::luminance(&image);
        drop(image);
        let long = plane.width.max(plane.height);
        if resolution == WorkResolution::Analysis && long > ANALYSIS_LONG_SIDE {
            let factor = ANALYSIS_LONG_SIDE as f64 / long as f64;
            return Ok(plane.resize_area(
                (plane.width as f64 * factor).round() as u32,
                (plane.height as f64 * factor).round() as u32,
            ));
        }
        Ok(plane)
    }

    /// Aligns the plane `target` to `reference` with the model of `mode`, choosing it from the
    /// matches in
    /// Auto mode.
    pub(crate) fn link(
        reference: &Plane,
        target: &Plane,
        mode: TransformMode,
        prior: Option<&Transform>,
        parameters: &AlignParameters,
        minimum_level: u32,
    ) -> Result<PairResult> {
        let matches = PairMatches::of(reference, target)?;
        let model = match Self::model_of(mode) {
            Some(model) => model,
            // Too few matches to choose: ECC alone, with the richer simple model.
            None => auto::AutoModelChoice::choose(&matches.matches)
                .map(|(model, _)| model)
                .unwrap_or(Model::Similarity),
        };
        PairAligner::align_matched(
            reference,
            target,
            &matches,
            model,
            prior,
            parameters,
            minimum_level,
        )
    }

    /// Whether the skip link (k, k + 2) is computed: always, or as a bridge when
    /// the neighbour link (k, k + 1) or (k - 1, k) failed.
    fn skip_needed(skip: SkipLinks, frame: usize, neighbour_failed: &[bool]) -> bool {
        skip == SkipLinks::Always
            || neighbour_failed[frame]
            || (frame > 0 && neighbour_failed[frame - 1])
    }

    /// Aligns every frame to the narrowest-field-of-view reference.
    ///
    /// Links join neighbours (k, k + 1) and skip frames (k, k + 2); only three
    /// planes are alive at a time. A link that fails to align is left out and the
    /// chain solver bridges it with the others; a frame no link reaches is an error.
    pub fn align(
        sources: &[&dyn FrameSource],
        mode: TransformMode,
        resolution: WorkResolution,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Alignment> {
        Self::align_with(
            sources,
            mode,
            resolution,
            &AlignParameters::default(),
            sink,
            cancel,
        )
    }

    /// [`StackAligner::align`] with the tuning of `parameters`.
    pub fn align_with(
        sources: &[&dyn FrameSource],
        mode: TransformMode,
        resolution: WorkResolution,
        parameters: &AlignParameters,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Alignment> {
        let planes = DecodedPlanes {
            sources,
            resolution,
        };
        let skip = if resolution == WorkResolution::Analysis {
            SkipLinks::Always
        } else {
            parameters.skip_links
        };
        let aligned = Self::align_planes(&planes, mode, skip, parameters, sink, cancel)?;
        if let Some(&frame) = aligned.unreached.first() {
            return Err(Self::unreached_error(
                frame,
                sources[frame].name(),
                &aligned.why,
            ));
        }
        Ok(aligned.alignment)
    }

    /// Aligns the frames of a cache at full resolution, reading the luminance
    /// planes from it. A frame that no link reaches is reported in `unreached`
    /// instead of failing the alignment, so the pipeline can leave it out.
    pub fn align_cached(
        cache: &FrameCache,
        mode: TransformMode,
        parameters: &AlignParameters,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<GroupAlignment> {
        Self::align_planes(
            &CachePlanes(cache),
            mode,
            parameters.skip_links,
            parameters,
            sink,
            cancel,
        )
    }

    /// The error for frame `frame`, named `name`, that no link reaches, with the last link failure.
    pub(crate) fn unreached_error(frame: usize, name: &str, why: &Option<String>) -> Error {
        let why = why
            .as_ref()
            .map(|reason| format!(": {e}", e = reason))
            .unwrap_or_default();
        Error::Invalid(format!(
            "frame {k} ({name}) could not be aligned to the others{why}",
            k = frame
        ))
    }

    /// The whole alignment in the order of the flow: per batch of frames the planes are decoded
    /// (features) and their neighbour and skip links measured (pair, model, refine) while the
    /// next planes decode; then the links are chained to the reference and the crop is taken.
    fn align_planes(
        source: &dyn PlaneSource,
        mode: TransformMode,
        skip: SkipLinks,
        parameters: &AlignParameters,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<GroupAlignment> {
        let run = AlignRun::start(source, mode, skip, parameters, cancel)?;
        let frame_count_total = run.frame_count;
        let mut planes: Vec<Option<Plane>> = (0..frame_count_total).map(|_| None).collect();
        let mut sizes = Vec::with_capacity(frame_count_total);
        let mut measured = MeasuredLinks::new(frame_count_total);
        let mut first = 0;
        while first < frame_count_total {
            cancel.check()?;
            let last = (first + run.batch).min(frame_count_total);
            let reach = (last + 2).min(frame_count_total);
            run.decode_missing(&mut planes, first, reach)?;
            for frame_index in first..last {
                let plane = AlignRun::plane(&planes, frame_index);
                sizes.push(Size {
                    width: plane.width,
                    height: plane.height,
                });
            }
            let fetched = run.measure_batch(&planes, first, last, &mut measured)?;
            for (frame, fetched_plane) in fetched {
                planes[frame] = Some(fetched_plane);
            }
            for (frame_index, slot) in planes.iter_mut().enumerate().take(last).skip(first) {
                *slot = None;
                sink.send(Progress::new(frame_index + 1, frame_count_total));
                // A sink that cancels stops the batch at once, not after its last frame.
                cancel.check()?;
            }
            first = last;
        }
        Self::solve_chain(measured, sizes)
    }

    /// Chains the measured links to the reference frame, finds the frames no link reaches and
    /// crops to the area every other frame covers.
    fn solve_chain(measured: MeasuredLinks, sizes: Vec<Size>) -> Result<GroupAlignment> {
        let frame_count = sizes.len();
        let MeasuredLinks {
            links,
            pairs,
            unreachable,
            ..
        } = measured;
        let solution = ChainSolver::solve(&links, &sizes)?;
        let mut transforms = Vec::with_capacity(frame_count);
        let mut unreached = Vec::new();
        for (frame, transform) in solution.transforms.iter().enumerate() {
            match transform {
                Some(transform) => transforms.push(*transform),
                None => {
                    transforms.push(Transform::identity());
                    unreached.push(frame);
                }
            }
        }
        let frames: Vec<(Size, Transform)> = (0..frame_count)
            .filter(|frame| !unreached.contains(frame))
            .map(|frame| (sizes[frame], transforms[frame]))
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
            why: unreachable.map(|error| error.to_string()),
        })
    }
}

/// What one alignment run reads: the planes' source, the mode and the settings, the thread pool
/// the links run on and the size of a batch of frames.
struct AlignRun<'a> {
    source: &'a dyn PlaneSource,
    mode: TransformMode,
    skip: SkipLinks,
    settings: &'a AlignParameters,
    cancel: &'a CancelToken,
    pool: rayon::ThreadPool,
    frame_count: usize,
    /// Links that run at a time.
    batch: usize,
}

/// What the run has measured so far.
struct MeasuredLinks {
    links: Vec<Link>,
    /// `pairs[k]` is the link between frames k and k + 1.
    pairs: Vec<Option<PairResult>>,
    /// The latest neighbour transform, where ECC alone starts from.
    prior: Option<Transform>,
    /// The error of the last link that failed.
    unreachable: Option<Error>,
    neighbour_failed: Vec<bool>,
}

/// The neighbour links of a batch, one per frame, with the prior each link's successor
/// starts from.
struct NeighbourLinks {
    near: Vec<Result<PairResult>>,
    prior_after: Vec<Option<Transform>>,
}

impl MeasuredLinks {
    /// Nothing measured yet, for `frame_count` frames.
    fn new(frame_count: usize) -> Self {
        Self {
            links: Vec::new(),
            pairs: Vec::new(),
            prior: None,
            unreachable: None,
            neighbour_failed: vec![false; frame_count],
        }
    }
}

impl<'a> AlignRun<'a> {
    /// A run over `source`, refused when it has no frames. Links run `parallel_links` at a
    /// time; the pool is wider so that the reductions inside a link use the whole machine.
    fn start(
        source: &'a dyn PlaneSource,
        mode: TransformMode,
        skip: SkipLinks,
        settings: &'a AlignParameters,
        cancel: &'a CancelToken,
    ) -> Result<Self> {
        let frame_count = source.frame_count();
        if frame_count == 0 {
            return Err(Error::Invalid("no frames to align".into()));
        }
        let threads = std::thread::available_parallelism().map_or(1, |count| count.get());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads((settings.parallel_links as usize).max(threads))
            .build()
            .map_err(|error| {
                Error::Invalid(format!(
                    "cannot start the alignment threads: {e}",
                    e = error
                ))
            })?;
        Ok(Self {
            source,
            mode,
            skip,
            settings,
            cancel,
            pool,
            frame_count,
            batch: settings.parallel_links as usize,
        })
    }

    /// The decoded plane `frame`. `decode_missing` fills `first..min(last + 2, n)` before any
    /// link of the batch reads a plane, and slots are cleared only after the batch.
    fn plane(planes: &[Option<Plane>], frame: usize) -> &Plane {
        planes[frame]
            .as_ref()
            .expect("decode_missing fills first..last+2 before the links read")
    }

    /// Decodes, in parallel, the planes in `first..reach` that are not decoded yet.
    fn decode_missing(
        &self,
        planes: &mut [Option<Plane>],
        first: usize,
        reach: usize,
    ) -> Result<()> {
        let missing: Vec<usize> = (first..reach)
            .filter(|&frame| planes[frame].is_none())
            .collect();
        let decoded: Vec<Result<Plane>> = self.pool.install(|| {
            missing
                .par_iter()
                .map(|&frame| self.source.plane(frame))
                .collect()
        });
        for (frame, plane) in missing.into_iter().zip(decoded) {
            planes[frame] = Some(plane?);
        }
        Ok(())
    }

    /// Measures the links of frames `first..last` while the planes of the next batch decode on
    /// another thread. Returns those planes with their indices.
    fn measure_batch(
        &self,
        planes: &[Option<Plane>],
        first: usize,
        last: usize,
        measured: &mut MeasuredLinks,
    ) -> Result<Vec<(usize, Plane)>> {
        let frame_count = self.frame_count;
        let reach = (last + 2).min(frame_count);
        // The next batch's frames decode while this batch's links run.
        let ahead = (reach..(last + self.batch + 2).min(frame_count)).collect::<Vec<usize>>();
        let (body, fetched) = std::thread::scope(|scope| {
            let fetch = scope.spawn(|| {
                ahead
                    .iter()
                    .map(|&frame| self.source.plane(frame).map(|plane| (frame, plane)))
                    .collect::<Result<Vec<_>>>()
            });
            let body = self.measure_links(planes, first, last, measured);
            let fetched = match fetch.join() {
                Ok(fetched) => fetched,
                // The decoding thread panicked: carry the panic on.
                Err(payload) => std::panic::resume_unwind(payload),
            };
            (body, fetched)
        });
        body?;
        fetched
    }

    /// The neighbour links (k, k + 1) and the skip links (k, k + 2) of the frames `first..last`,
    /// recorded in `measured`.
    fn measure_links(
        &self,
        planes: &[Option<Plane>],
        first: usize,
        last: usize,
        measured: &mut MeasuredLinks,
    ) -> Result<()> {
        let frame_count = self.frame_count;
        let neighbours: Vec<usize> = (first..last)
            .filter(|&frame| frame + 1 < frame_count)
            .collect();
        let NeighbourLinks {
            mut near,
            prior_after,
        } = self.measure_neighbours(planes, &neighbours, measured)?;
        let mut far = self.measure_skips(planes, &neighbours, &prior_after, measured);
        for (position, &frame) in neighbours.iter().enumerate() {
            let results = [
                (
                    frame + 1,
                    Some(std::mem::replace(
                        &mut near[position],
                        Err(Error::Cancelled),
                    )),
                ),
                (frame + 2, far[position].take()),
            ];
            for (far_frame, result) in results {
                let Some(result) = result else { continue };
                let result = match result {
                    Ok(link) => Some(link),
                    Err(Error::Cancelled) => return Err(Error::Cancelled),
                    Err(error) => {
                        measured.unreachable = Some(error);
                        None
                    }
                };
                if let Some(link) = &result {
                    measured.links.push(Link {
                        from: frame,
                        to: far_frame,
                        transform: link.transform,
                    });
                }
                if far_frame == frame + 1 {
                    measured.pairs.push(result);
                }
            }
        }
        Ok(())
    }

    /// The links (k, k + 1) for `neighbours`, in parallel, with the prior each started from.
    fn measure_neighbours(
        &self,
        planes: &[Option<Plane>],
        neighbours: &[usize],
        measured: &mut MeasuredLinks,
    ) -> Result<NeighbourLinks> {
        let start_prior = measured.prior;
        let mut near: Vec<Result<PairResult>> = self.pool.install(|| {
            neighbours
                .par_iter()
                .map(|&frame| {
                    self.cancel.check()?;
                    StackAligner::link(
                        AlignRun::plane(planes, frame),
                        AlignRun::plane(planes, frame + 1),
                        self.mode,
                        start_prior.as_ref(),
                        self.settings,
                        0,
                    )
                })
                .collect()
        });
        // A link that fell back to ECC alone starts from the latest neighbour
        // result before it; where that differs from the prior it ran with, run
        // it again in order, so the outcome does not depend on `parallel_links`.
        let mut prior_after = Vec::with_capacity(neighbours.len());
        for (position, &frame) in neighbours.iter().enumerate() {
            let needs_prior = match &near[position] {
                Ok(link) => link.ecc_only,
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(_) => true,
            };
            if needs_prior && start_prior != measured.prior {
                self.cancel.check()?;
                near[position] = StackAligner::link(
                    AlignRun::plane(planes, frame),
                    AlignRun::plane(planes, frame + 1),
                    self.mode,
                    measured.prior.as_ref(),
                    self.settings,
                    0,
                );
            }
            if let Ok(link) = &near[position] {
                measured.prior = Some(link.transform);
            }
            prior_after.push(measured.prior);
            measured.neighbour_failed[frame] = near[position].is_err();
        }
        Ok(NeighbourLinks { near, prior_after })
    }

    /// The skip links (k, k + 2): every one, or only those that bridge a failed neighbour link.
    /// One entry per neighbour, `None` where the link is not measured.
    fn measure_skips(
        &self,
        planes: &[Option<Plane>],
        neighbours: &[usize],
        prior_after: &[Option<Transform>],
        measured: &MeasuredLinks,
    ) -> Vec<Option<Result<PairResult>>> {
        let frame_count = self.frame_count;
        let skipping: Vec<usize> = neighbours
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, frame)| {
                frame + 2 < frame_count
                    && StackAligner::skip_needed(self.skip, frame, &measured.neighbour_failed)
            })
            .map(|(position, _)| position)
            .collect();
        let mut far: Vec<Option<Result<PairResult>>> =
            (0..neighbours.len()).map(|_| None).collect();
        let done: Vec<(usize, Result<PairResult>)> = self.pool.install(|| {
            skipping
                .par_iter()
                .map(|&position| {
                    let frame = neighbours[position];
                    let link = self.cancel.check().and_then(|()| {
                        let floor = self.settings.skip_link_minimum_level;
                        let (first, second) = (
                            AlignRun::plane(planes, frame),
                            AlignRun::plane(planes, frame + 2),
                        );
                        StackAligner::link(
                            first,
                            second,
                            self.mode,
                            prior_after[position].as_ref(),
                            self.settings,
                            floor,
                        )
                    });
                    (position, link)
                })
                .collect()
        });
        for (position, link) in done {
            far[position] = Some(link);
        }
        far
    }
}

/// Where the planes to align come from.
trait PlaneSource: Sync {
    /// The number of frames.
    fn frame_count(&self) -> usize;
    /// The luminance plane of `frame`.
    fn plane(&self, frame: usize) -> Result<Plane>;
}

/// Frames decoded on demand (the file-based entry points).
struct DecodedPlanes<'a> {
    sources: &'a [&'a dyn FrameSource],
    resolution: WorkResolution,
}

impl PlaneSource for DecodedPlanes<'_> {
    fn frame_count(&self) -> usize {
        self.sources.len()
    }

    fn plane(&self, frame: usize) -> Result<Plane> {
        StackAligner::work_plane(self.sources[frame], self.resolution)
    }
}

/// Full-resolution luminance read from the frame cache: nothing is decoded.
struct CachePlanes<'a>(&'a FrameCache);

impl PlaneSource for CachePlanes<'_> {
    fn frame_count(&self) -> usize {
        self.0.frame_count()
    }

    fn plane(&self, frame: usize) -> Result<Plane> {
        Ok(self.0.luma_plane(frame))
    }
}

/// An alignment with what the pipeline needs to go on from it.
#[derive(Clone, Debug)]
pub struct GroupAlignment {
    /// The alignment of the frames.
    pub alignment: Alignment,
    /// Every link that was measured, in frame indices.
    pub links: Vec<Link>,
    /// Frames no link connects to the reference's group: their transform is the
    /// identity and they take no part in the crop.
    pub unreached: Vec<usize>,
    /// The error of the last link that failed, for messages.
    pub why: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the on-failure policy, a skip link is computed only where a neighbour link failed.
    #[test]
    fn failed_neighbour_link_is_bridged_by_a_skip_link_on_failure() {
        // Neighbour links 0-1, 1-2 ok; 2-3 failed; 3-4 ok.
        let failed = [false, false, true, false, false];
        let bridged: Vec<usize> = (0..3)
            .filter(|&frame| StackAligner::skip_needed(SkipLinks::OnFailure, frame, &failed))
            .collect();
        // 2-4 bridges the failed 2-3; so does 3-5, one frame further.
        assert_eq!(bridged, vec![2]);
        assert!(StackAligner::skip_needed(SkipLinks::OnFailure, 3, &failed));
        assert!(!StackAligner::skip_needed(SkipLinks::OnFailure, 0, &failed));
        for frame in 0..5 {
            assert!(StackAligner::skip_needed(SkipLinks::Always, frame, &failed));
        }
        assert!(!(0..5).any(|frame| StackAligner::skip_needed(
            SkipLinks::OnFailure,
            frame,
            &[false; 5]
        )));
    }
}
