//! One group from frames to a TIFF: full-resolution alignment, fusion of the
//! aligned frames, export (design.md "stack").

use super::settings::{MethodChoice, StackSettings};
use crate::align::chain::{ChainSolver, Link};
use crate::align::crop::CommonCrop;
use crate::align::model::Transform;
use crate::align::resample::Resampler;
use crate::align::{Alignment, GroupAlignment, StackAligner};
use crate::fusion::depth_map::fgs::FgsRegulariser;
use crate::fusion::depth_map::{DepthMap, DepthMapParameters};
use crate::fusion::pyramid_maximum::Pyramid;
use crate::fusion::{AlignedFrame, AlignedFrames, FusionMethod, StripSpan};
use crate::image::{Rectangle, Rgb16, Size, StripF32};
use crate::io::cache::{Built, CachedFrames, DecodeWorkers, FrameCache};
use crate::io::icc::IccProfile;
use crate::io::output_path::OutputPath;
use crate::io::source::FrameSource;
use crate::io::tiff::TiffWriter;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::GroupId;
use crate::outlier::classify::{FrameClass, LinkMetrics};
use crate::outlier::{FrameAnalysis, GroupAnalysis, Level, Metric, MetricValue, OutlierAnalysis};
use crate::{Error, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the pipeline needs to stack one group: the frames in order and the
/// directory whose `stacked/` subdirectory receives the TIFF.
#[derive(Clone)]
pub struct GroupJob {
    /// The library group the job stacks.
    pub group: GroupId,
    /// The name of the group, used in the output file name.
    pub name: String,
    /// The folder the stacked image is written to.
    pub directory: PathBuf,
    /// The frame sources of the group, in order.
    pub frames: Vec<Arc<dyn FrameSource>>,
}

/// What a group reports while it runs.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupEvent {
    /// The frame cache has decoded `done` of `total` frames.
    Preparing(Progress),
    /// Alignment has handled `done` of `total` frames.
    Aligning(Progress),
    /// The classification has measured `done` of `total` neighbour pairs.
    Checking(Progress),
    /// Every frame is classified; excluded frames are left out of the blend.
    Classified(GroupAnalysis),
    /// The region every frame covers; the output has its size.
    Cropped(Rectangle),
    /// Fusion has finished `done` of `total` steps.
    Fusing(Progress),
    /// A frame that could not be decoded was left out of the group.
    FrameDropped {
        /// The file name of the frame.
        name: String,
        /// Why the frame was left out.
        reason: String,
    },
}

/// A frame decoded into memory with its transform to the reference and the crop, ready to be read
/// in strips.
struct DecodedFrame {
    image: Rgb16,
    transform: Transform,
    crop: Rectangle,
}

impl AlignedFrame for DecodedFrame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        Resampler::strip(
            &self.image,
            &self.transform,
            self.crop,
            span.load_y0,
            span.load_rows,
        )
    }
}

/// The frames of a group in the reference geometry, cropped to the region
/// every frame covers. Each pixel is one interpolation of the decoded
/// samples with the frame's composed transform (STK-02).
pub struct AlignedGroup {
    frames: Vec<Arc<dyn FrameSource>>,
    transforms: Vec<Transform>,
    crop: Rectangle,
}

impl AlignedGroup {
    /// The aligned group of `frames` with the transforms and crop of `alignment`.
    pub fn new(frames: Vec<Arc<dyn FrameSource>>, alignment: &Alignment) -> Self {
        Self {
            frames,
            transforms: alignment.transforms.clone(),
            crop: alignment.crop,
        }
    }

    /// The size of the output: the crop rectangle.
    pub fn size(&self) -> Size {
        Size {
            width: self.crop.width,
            height: self.crop.height,
        }
    }
}

impl AlignedFrames for AlignedGroup {
    fn frame_count(&self) -> usize {
        self.frames.len()
    }

    fn open(&self, frame: usize) -> Result<Box<dyn AlignedFrame>> {
        Ok(Box::new(DecodedFrame {
            image: self.frames[frame].decode(false)?,
            transform: self.transforms[frame],
            crop: self.crop,
        }))
    }
}

/// What the pipeline keeps of a finished group so that a re-fuse can start
/// from it without decoding the whole group or aligning again.
#[derive(Clone)]
pub struct GroupRecord {
    /// The frames of the job, in order.
    pub frames: Vec<Arc<dyn FrameSource>>,
    /// Job index of each frame that decoded, in cache order.
    pub kept: Vec<usize>,
    /// The processing alignment, in cache indices.
    pub alignment: Alignment,
    /// Every link the alignment measured, in cache indices.
    pub links: Vec<Link>,
    /// Links added to bridge frames that were left out, in cache indices.
    pub bridges: Vec<Link>,
    /// Class and deciding metrics per frame of the job.
    pub analysis: GroupAnalysis,
    /// The frames that were fused, as job indices in order.
    pub fused: Vec<usize>,
    /// The transform of each fused frame, from the reference to the frame.
    pub fused_transforms: Vec<Transform>,
    /// The region every fused frame covers.
    pub crop: Rectangle,
    /// The TIFF the group wrote.
    pub output: PathBuf,
}

impl GroupRecord {
    /// The sources of the frames in `include`, or why one cannot be included.
    fn included_sources(&self, include: &[usize]) -> Result<Vec<Arc<dyn FrameSource>>> {
        if let Some(&bad) = include
            .iter()
            .find(|job_index| !self.kept.contains(job_index))
        {
            return Err(Error::Invalid(format!(
                "{} could not be decoded and cannot be included",
                self.frames[bad].name()
            )));
        }
        Ok(include
            .iter()
            .map(|&job_index| self.frames[job_index].clone())
            .collect())
    }

    /// Fuses the frames of `include` (indices into `self.frames`, ascending)
    /// again from the kept links, without aligning the group: the included frames
    /// are decoded into a new cache, the chain is solved over them and the TIFF of
    /// the first run is overwritten.
    pub fn refuse(
        &self,
        include: &[usize],
        settings: &StackSettings,
        method: &dyn FusionMethod,
        sink: &dyn EventSink<GroupEvent>,
        cancel: &CancelToken,
    ) -> Result<PathBuf> {
        cancel.check()?;
        settings.validate()?;
        if include.len() < 2 {
            return Err(Error::Invalid("a stack needs at least 2 frames".into()));
        }
        let sources = self.included_sources(include)?;
        let preparing = |progress: Progress| sink.send(GroupEvent::Preparing(progress));
        let built = FrameCache::build_dropping_for(
            &sources,
            DecodeWorkers::threads(method.needs_colour_cache()),
            method.needs_colour_cache(),
            cancel,
            &preparing,
        )?;
        if let Some((frame, reason)) = built.dropped.first() {
            return Err(Error::Invalid(format!(
                "{} cannot be decoded: {reason}",
                sources[*frame].name()
            )));
        }
        let cache = Arc::new(built.cache);
        // Old cache index -> job index -> new cache index.
        let new_of_job: HashMap<usize, usize> = include
            .iter()
            .enumerate()
            .map(|(position, &job_index)| (job_index, position))
            .collect();
        let remap = |link: &Link| -> Option<Link> {
            Some(Link {
                from: *new_of_job.get(self.kept.get(link.from)?)?,
                to: *new_of_job.get(self.kept.get(link.to)?)?,
                transform: link.transform,
            })
        };
        let links: Vec<Link> = self.links.iter().filter_map(remap).collect();
        let known: Vec<Link> = self.bridges.iter().filter_map(remap).collect();
        let members: Vec<usize> = (0..cache.frame_count()).collect();
        let resolved = Resolved::chain(&cache, &links, &known, &members, settings, cancel)?;
        sink.send(GroupEvent::Cropped(resolved.crop));
        let frames = CachedFrames::new(cache.clone(), members, resolved.transforms, resolved.crop);
        let fusing = |progress: Progress| sink.send(GroupEvent::Fusing(progress));
        let image = method.fuse(&frames, frames.size(), &fusing, cancel)?;
        GroupPipeline::write_output(&self.output, &image, cancel)?;
        Ok(self.output.clone())
    }
}

/// What a group produces: the TIFF and what a re-fuse needs.
pub struct GroupResult {
    /// The TIFF the group wrote.
    pub output: PathBuf,
    /// What a re-fuse of the group starts from.
    pub record: GroupRecord,
}

/// The cache, the alignment and the classification of a group.
struct Prepared {
    cache: Arc<FrameCache>,
    kept: Vec<usize>,
    aligned: GroupAlignment,
    /// Per frame of the job.
    analysis: GroupAnalysis,
    /// Cache indices of the frames that are fused, in order.
    included: Vec<usize>,
}

impl Prepared {
    /// The analysis of the cache frames laid out per frame of the job; frames
    /// that did not decode are excluded with the decoder's message. An error
    /// when a frame is neither kept nor dropped.
    fn in_job_order(
        jobs: usize,
        kept: &[usize],
        dropped: &[(usize, String)],
        cached: GroupAnalysis,
    ) -> Result<GroupAnalysis> {
        let mut frames: Vec<Option<FrameAnalysis>> = (0..jobs).map(|_| None).collect();
        for (&job, frame) in kept.iter().zip(cached.frames) {
            frames[job] = Some(frame);
        }
        for (job, reason) in dropped {
            frames[*job] = Some(FrameAnalysis {
                class: FrameClass::Excluded,
                deciding: Vec::new(),
                decode_error: Some(reason.clone()),
            });
        }
        let links = cached
            .links
            .into_iter()
            .map(|link| LinkMetrics {
                from: kept[link.from],
                to: kept[link.to],
                metrics: link.metrics,
            })
            .collect();
        Ok(GroupAnalysis {
            frames: frames
                .into_iter()
                .enumerate()
                .map(|(job, frame)| {
                    frame.ok_or_else(|| {
                        Error::Invalid(format!("frame {job} is neither kept nor dropped"))
                    })
                })
                .collect::<Result<Vec<_>>>()?,
            links,
        })
    }
}

/// A bridge link that could not be measured.
struct BridgeFailure {
    /// The cache index of the frame the link was to reach.
    to: usize,
    /// The link's own error, as text.
    reason: String,
}

/// The chain solved over the frames that are fused.
struct Resolved {
    /// Per member, reference to frame coordinates.
    transforms: Vec<Transform>,
    crop: Rectangle,
    /// Links computed to bridge frames that are not members.
    bridges: Vec<Link>,
}

impl Resolved {
    /// The position of every member (cache index) in `members`.
    fn compact_index(members: &[usize]) -> HashMap<usize, usize> {
        members
            .iter()
            .enumerate()
            .map(|(compact, &frame)| (frame, compact))
            .collect()
    }

    /// The links that join two members, plus a full-resolution bridging link
    /// across every place where a left-out frame separated two members (`known`
    /// holds bridges computed earlier, which are reused). Returns the usable
    /// links, apart the bridges, and every bridge that failed.
    fn bridge_gaps(
        cache: &FrameCache,
        links: &[Link],
        known: &[Link],
        members: &[usize],
        settings: &StackSettings,
        cancel: &CancelToken,
    ) -> Result<(Vec<Link>, Vec<Link>, Vec<BridgeFailure>)> {
        let compact = Self::compact_index(members);
        let mut failures = Vec::new();
        let mut usable: Vec<Link> = links
            .iter()
            .filter(|link| compact.contains_key(&link.from) && compact.contains_key(&link.to))
            .copied()
            .collect();
        let mut bridges = Vec::new();
        for pair in members.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            if usable.iter().any(|link| link.from == from && link.to == to) {
                continue;
            }
            if let Some(target) = known.iter().find(|link| link.from == from && link.to == to) {
                bridges.push(*target);
                continue;
            }
            cancel.check()?;
            let (reference, target) = (cache.luma_plane(from), cache.luma_plane(to));
            match StackAligner::link(
                &reference,
                &target,
                settings.transform,
                None,
                &settings.align,
                0,
            ) {
                Ok(result) => bridges.push(Link {
                    from,
                    to,
                    transform: result.transform,
                }),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                // The chain solver reports a frame that nothing reaches; keep every reason.
                Err(error) => failures.push(BridgeFailure {
                    to,
                    reason: format!("{from} to {to}: {error}"),
                }),
            }
        }
        usable.extend(bridges.iter().copied());
        Ok((usable, bridges, failures))
    }

    /// The transform of every member of the solved chain, or an error naming a
    /// member the chain does not reach, with the bridge failures that were to reach it (or all of
    /// them when none names it).
    fn member_transforms(
        chain_transforms: &[Option<Transform>],
        members: &[usize],
        failures: &[BridgeFailure],
    ) -> Result<Vec<Transform>> {
        let mut transforms = Vec::with_capacity(members.len());
        for (index, transform) in chain_transforms.iter().enumerate() {
            match transform {
                Some(transform) => transforms.push(*transform),
                None => {
                    let reason = Self::failure_text(failures, members[index]);
                    return Err(Error::Invalid(format!(
                        "frame {} could not be aligned to the others after the excluded frames were left out{reason}",
                        members[index]
                    )));
                }
            }
        }
        Ok(transforms)
    }

    /// The bridge failures to show for the unreached frame `frame`: those whose link was to
    /// reach it, else all of them, joined with "; "; empty when no bridge failed.
    fn failure_text(failures: &[BridgeFailure], frame: usize) -> String {
        let named: Vec<&BridgeFailure> = failures
            .iter()
            .filter(|failure| failure.to == frame)
            .collect();
        let shown: Vec<&str> = if named.is_empty() {
            failures
                .iter()
                .map(|failure| failure.reason.as_str())
                .collect()
        } else {
            named
                .iter()
                .map(|failure| failure.reason.as_str())
                .collect()
        };
        if shown.is_empty() {
            String::new()
        } else {
            format!(": bridge link {}", shown.join("; "))
        }
    }

    /// Solves the chain over `members` (cache indices, ascending) alone, with
    /// the links and bridges of [`Resolved::bridge_gaps`].
    fn chain(
        cache: &FrameCache,
        links: &[Link],
        known: &[Link],
        members: &[usize],
        settings: &StackSettings,
        cancel: &CancelToken,
    ) -> Result<Resolved> {
        let compact = Self::compact_index(members);
        let (usable, bridges, failures) =
            Self::bridge_gaps(cache, links, known, members, settings, cancel)?;
        let compact_links: Vec<Link> = usable
            .iter()
            .map(|link| Link {
                from: compact[&link.from],
                to: compact[&link.to],
                transform: link.transform,
            })
            .collect();
        let sizes: Vec<Size> = members.iter().map(|&frame| cache.size(frame)).collect();
        let solution = ChainSolver::solve(&compact_links, &sizes)?;
        let transforms = Self::member_transforms(&solution.transforms, members, &failures)?;
        let frames: Vec<(Size, Transform)> = sizes
            .iter()
            .copied()
            .zip(transforms.iter().copied())
            .collect();
        let crop = CommonCrop::of(&frames, sizes[solution.reference])?;
        Ok(Resolved {
            transforms,
            crop,
            bridges,
        })
    }
}

/// Runs one group from its frames to a TIFF: decode, cache, align, outliers,
/// fusion, write (design.md "Pipeline order per group").
pub struct GroupPipeline<'a> {
    job: &'a GroupJob,
    settings: &'a StackSettings,
    sink: &'a dyn EventSink<GroupEvent>,
    cancel: &'a CancelToken,
}

impl GroupPipeline<'_> {
    /// The fusion method the settings choose.
    pub fn fusion_method(settings: &StackSettings) -> Box<dyn FusionMethod> {
        match settings.method {
            MethodChoice::DepthMap => Box::new(DepthMap::new(
                DepthMapParameters {
                    smoothing_radius: settings.depth_map.smoothing_radius as f32,
                    transition_width: settings.depth_map.transition_width,
                },
                Box::new(FgsRegulariser::default()),
            )),
            MethodChoice::Pyramid => Box::new(Pyramid::new(settings.pyramid)),
        }
    }

    /// The error of a group `name` that has fewer than two frames.
    fn too_few(name: &str) -> Error {
        Error::Invalid(format!("{name} needs at least 2 frames"))
    }

    /// Classifies the frames of a group the way processing does (cache, full
    /// resolution alignment, classification from it), without fusing or writing.
    /// Frames come back in the order of `job.frames`.
    pub fn classify(
        job: &GroupJob,
        settings: &StackSettings,
        cancel: &CancelToken,
    ) -> Result<GroupAnalysis> {
        settings.validate()?;
        let pipeline = GroupPipeline {
            job,
            settings,
            sink: &|_: GroupEvent| {},
            cancel,
        };
        Ok(pipeline.prepare(false, false)?.analysis)
    }

    /// Decodes the frames into a cache. A frame that cannot be decoded is
    /// dropped, with an event; fewer than two frames left fail the group.
    fn build_cache(&self, colour: bool) -> Result<Built> {
        let preparing = |progress: Progress| self.sink.send(GroupEvent::Preparing(progress));
        let built = FrameCache::build_dropping_for(
            &self.job.frames,
            DecodeWorkers::threads(colour),
            colour,
            self.cancel,
            &preparing,
        )?;
        for (frame, reason) in &built.dropped {
            self.sink.send(GroupEvent::FrameDropped {
                name: self.job.frames[*frame].name().to_owned(),
                reason: reason.clone(),
            });
        }
        if built.kept.len() < 2 {
            return Err(Self::too_few(&self.job.name));
        }
        Ok(built)
    }

    /// Aligns the frames of `cache`. With `strict`, a frame that no link reaches
    /// fails the group with a reason naming it (Q4); without it the frame is
    /// classified excluded.
    fn align(&self, cache: &FrameCache, kept: &[usize], strict: bool) -> Result<GroupAlignment> {
        let aligning = |progress: Progress| self.sink.send(GroupEvent::Aligning(progress));
        let aligned = StackAligner::align_cached(
            cache,
            self.settings.transform,
            &self.settings.align,
            &aligning,
            self.cancel,
        )?;
        // SPEC_DEVIATION: a frame no link reaches fails the group (Q4) instead of being left out as excluded.
        // Reason: tests/stacking/pipeline.rs `unalignable_frame_fails_group_naming_the_frame` (unchanged criterion)
        // requires it; classification of such a frame (OUT-01 AC 4) still works through `GroupPipeline::classify`.
        if let Some(&frame) = aligned.unreached.first()
            && (strict || cache.frame_count() - aligned.unreached.len() < 2)
        {
            return Err(StackAligner::unreached_error(
                frame,
                self.job.frames[kept[frame]].name(),
                &aligned.why,
            ));
        }
        Ok(aligned)
    }

    /// Classifies the frames of `cache` from `aligned`; a frame no link reaches
    /// is excluded whatever the chain says.
    fn classify_aligned(
        &self,
        cache: &FrameCache,
        aligned: &GroupAlignment,
    ) -> Result<GroupAnalysis> {
        let checking = |progress: Progress| self.sink.send(GroupEvent::Checking(progress));
        let mut verdicts = OutlierAnalysis::run_reporting(cache, aligned, &checking, self.cancel)?;
        for &frame in &aligned.unreached {
            let verdict = &mut verdicts.frames[frame];
            if verdict.class != FrameClass::Excluded {
                verdict.class = FrameClass::Excluded;
                verdict.deciding = vec![MetricValue {
                    metric: Metric::AlignmentFailed,
                    value: 1.0,
                    level: Level::Exclude,
                }];
            }
        }
        Ok(verdicts)
    }

    /// Builds the cache, aligns from it and classifies from that alignment.
    /// A frame that cannot be decoded is dropped (with an event) and reported as
    /// excluded with the decoder's message.
    ///
    /// With `strict`, a frame that no link reaches fails the group with a reason
    /// naming it (Q4); without it the frame is classified excluded.
    fn prepare(&self, strict: bool, colour: bool) -> Result<Prepared> {
        let built = self.build_cache(colour)?;
        let (cache, kept, dropped) = (Arc::new(built.cache), built.kept, built.dropped);
        let aligned = self.align(&cache, &kept, strict)?;
        let verdicts = self.classify_aligned(&cache, &aligned)?;
        let included: Vec<usize> = (0..cache.frame_count())
            .filter(|&frame| verdicts.frames[frame].class != FrameClass::Excluded)
            .collect();
        let analysis = Prepared::in_job_order(self.job.frames.len(), &kept, &dropped, verdicts)?;
        self.sink.send(GroupEvent::Classified(analysis.clone()));
        Ok(Prepared {
            cache,
            kept,
            aligned,
            analysis,
            included,
        })
    }

    /// The transforms and crop of the frames that are fused: the alignment as it
    /// is when every frame is in, else the chain solved without the excluded ones.
    fn resolve_included(&self, prepared: &Prepared) -> Result<Resolved> {
        if prepared.included.len() == prepared.cache.frame_count() {
            let alignment = &prepared.aligned.alignment;
            Ok(Resolved {
                transforms: alignment.transforms.clone(),
                crop: alignment.crop,
                bridges: Vec::new(),
            })
        } else {
            Resolved::chain(
                &prepared.cache,
                &prepared.aligned.links,
                &[],
                &prepared.included,
                self.settings,
                self.cancel,
            )
        }
    }

    /// Fuses the included frames of `prepared` from the cache.
    fn fuse(
        &self,
        prepared: &Prepared,
        resolved: &Resolved,
        method: &dyn FusionMethod,
    ) -> Result<Rgb16> {
        let frames = CachedFrames::new(
            prepared.cache.clone(),
            prepared.included.clone(),
            resolved.transforms.clone(),
            resolved.crop,
        );
        let fusing = |progress: Progress| self.sink.send(GroupEvent::Fusing(progress));
        method.fuse(&frames, frames.size(), &fusing, self.cancel)
    }

    /// Writes `image` to `path`; the write cannot be interrupted, so a
    /// cancellation is decided before it starts.
    fn write_output(path: &Path, image: &Rgb16, cancel: &CancelToken) -> Result<()> {
        cancel.check()?;
        let began = std::time::Instant::now();
        let result = TiffWriter::write(path, image, &IccProfile::srgb_primaries_bt709_curve());
        crate::fusion::timing::Stage::Write.record(began);
        result
    }

    /// Runs the group in the order of the flow: decode, cache, align, outliers
    /// (all in `prepare`), then the chain over the included frames, fusion and
    /// the TIFF.
    fn run(&self, method: &dyn FusionMethod) -> Result<GroupResult> {
        self.cancel.check()?;
        self.settings.validate()?;
        if self.job.frames.len() < 2 {
            return Err(Self::too_few(&self.job.name));
        }
        // Fail early on an unwritable output directory, before minutes of work.
        std::fs::create_dir_all(self.job.directory.join("stacked"))?;
        let prepared = self.prepare(true, method.needs_colour_cache())?;
        if prepared.included.len() < 2 {
            return Err(Error::Invalid(format!(
                "{} has fewer than 2 frames left after the excluded ones are left out",
                self.job.name
            )));
        }
        let resolved = self.resolve_included(&prepared)?;
        self.sink.send(GroupEvent::Cropped(resolved.crop));
        let image = self.fuse(&prepared, &resolved, method)?;
        let output =
            OutputPath::next_free(&self.job.directory, Path::new(self.job.frames[0].name()));
        Self::write_output(&output, &image, self.cancel)?;
        let record = GroupRecord {
            frames: self.job.frames.clone(),
            kept: prepared.kept.clone(),
            alignment: prepared.aligned.alignment,
            links: prepared.aligned.links,
            bridges: resolved.bridges,
            analysis: prepared.analysis,
            fused: prepared
                .included
                .iter()
                .map(|&frame| prepared.kept[frame])
                .collect(),
            fused_transforms: resolved.transforms,
            crop: resolved.crop,
            output: output.clone(),
        };
        Ok(GroupResult { output, record })
    }

    /// Stacks one group into `<dir>/stacked/<first-stem>_stack[-N].tif` and
    /// returns the path. Frames that fail to decode are dropped; the group fails
    /// when fewer than 2 remain, when a frame cannot be aligned (the reason names
    /// it) or when the output cannot be written. A cancelled group leaves no file.
    pub fn process(
        job: &GroupJob,
        settings: &StackSettings,
        sink: &dyn EventSink<GroupEvent>,
        cancel: &CancelToken,
    ) -> Result<PathBuf> {
        Self::process_with(job, settings, &*Self::fusion_method(settings), sink, cancel)
    }

    /// [`GroupPipeline::process`] with a fusion method of the caller's choosing,
    /// for tools that compare methods or regularisers; `settings` still drives alignment.
    pub fn process_with(
        job: &GroupJob,
        settings: &StackSettings,
        method: &dyn FusionMethod,
        sink: &dyn EventSink<GroupEvent>,
        cancel: &CancelToken,
    ) -> Result<PathBuf> {
        Ok(Self::process_full(job, settings, method, sink, cancel)?.output)
    }

    /// [`GroupPipeline::process_with`] that also returns what a re-fuse needs.
    /// Order (design.md "Pipeline order per group"): cache, alignment from the
    /// cache, classification from it, excluded frames left out and the chain
    /// solved without them, fusion from the cache, TIFF.
    pub fn process_full(
        job: &GroupJob,
        settings: &StackSettings,
        method: &dyn FusionMethod,
        sink: &dyn EventSink<GroupEvent>,
        cancel: &CancelToken,
    ) -> Result<GroupResult> {
        GroupPipeline {
            job,
            settings,
            sink,
            cancel,
        }
        .run(method)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame that is neither kept nor dropped is an error naming it, not a panic.
    #[test]
    fn a_frame_not_kept_is_an_error() {
        let cached = GroupAnalysis {
            frames: vec![FrameAnalysis {
                class: FrameClass::Included,
                deciding: Vec::new(),
                decode_error: None,
            }],
            links: Vec::new(),
        };
        let error = Prepared::in_job_order(3, &[0], &[], cached).unwrap_err();
        assert!(error.to_string().contains("frame 1"), "{error}");
    }

    /// The reason a bridge link failed reaches the error of the frame it left unreached.
    #[test]
    fn an_unreached_member_error_keeps_the_bridge_reason() {
        let failures = [BridgeFailure {
            to: 2,
            reason: "1 to 2: too few matches".into(),
        }];
        let error = Resolved::member_transforms(&[None], &[2], &failures).unwrap_err();
        assert!(error.to_string().contains("too few matches"), "{error}");
    }

    /// Only the failures that name the unreached frame are shown when some do, and every one,
    /// joined with "; ", when none does.
    #[test]
    fn unreached_member_errors_show_the_failures_that_name_the_frame() {
        let failures = [
            BridgeFailure {
                to: 2,
                reason: "1 to 2: too few matches".into(),
            },
            BridgeFailure {
                to: 5,
                reason: "4 to 5: no overlap".into(),
            },
        ];
        let named = Resolved::member_transforms(&[None], &[5], &failures).unwrap_err();
        assert!(named.to_string().contains("no overlap"), "{named}");
        assert!(!named.to_string().contains("too few"), "{named}");
        let joined = Resolved::member_transforms(&[None], &[9], &failures).unwrap_err();
        assert!(
            joined
                .to_string()
                .contains("too few matches; 4 to 5: no overlap"),
            "{joined}"
        );
    }
}
