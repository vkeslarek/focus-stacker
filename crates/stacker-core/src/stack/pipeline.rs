//! One group from frames to a TIFF: full-resolution alignment, fusion of the
//! aligned frames, export (design.md "stack").

use super::settings::{MethodChoice, StackSettings};
use crate::align::chain::{ChainSolver, Link};
use crate::align::crop::CommonCrop;
use crate::align::model::Transform;
use crate::align::resample::Resampler;
use crate::align::{Alignment, GroupAlignment, StackAligner};
use crate::fusion::dmap::fgs::FgsRegulariser;
use crate::fusion::dmap::{DepthMap, DepthMapParams};
use crate::fusion::pmax::Pyramid;
use crate::fusion::{AlignedFrame, AlignedFrames, FusionMethod, StripSpan};
use crate::image::{Rect, Rgb16, Size, StripF32};
use crate::io::cache::{CachedFrames, DecodeWorkers, FrameCache};
use crate::io::icc::IccProfile;
use crate::io::output_path::OutputPath;
use crate::io::source::FrameSource;
use crate::io::tiff::TiffWriter;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::GroupId;
use crate::outlier::classify::{FrameClass, LinkMetrics};
use crate::outlier::{
    FrameAnalysis, GroupAnalysis, Level, Metric, MetricValue, classify_aligned_reporting,
};
use crate::{Error, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What the pipeline needs to stack one group: the frames in order and the
/// directory whose `stacked/` subdirectory receives the TIFF.
#[derive(Clone)]
pub struct GroupJob {
    pub group: GroupId,
    pub name: String,
    pub dir: PathBuf,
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
    Cropped(Rect),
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

struct DecodedFrame {
    image: Rgb16,
    transform: Transform,
    crop: Rect,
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
    crop: Rect,
}

impl AlignedGroup {
    pub fn new(frames: Vec<Arc<dyn FrameSource>>, alignment: &Alignment) -> Self {
        Self {
            frames,
            transforms: alignment.transforms.clone(),
            crop: alignment.crop,
        }
    }

    pub fn size(&self) -> Size {
        Size {
            width: self.crop.width,
            height: self.crop.height,
        }
    }
}

impl AlignedFrames for AlignedGroup {
    fn len(&self) -> usize {
        self.frames.len()
    }

    fn open(&self, k: usize) -> Result<Box<dyn AlignedFrame>> {
        Ok(Box::new(DecodedFrame {
            image: self.frames[k].decode(false)?,
            transform: self.transforms[k],
            crop: self.crop,
        }))
    }
}

/// The fusion method the settings choose.
pub fn fusion_method(settings: &StackSettings) -> Box<dyn FusionMethod> {
    match settings.method {
        MethodChoice::DepthMap => Box::new(DepthMap::new(
            DepthMapParams {
                smoothing_radius: settings.depth_map.smoothing_radius as f32,
                transition_width: settings.depth_map.transition_width,
            },
            Box::new(FgsRegulariser::default()),
        )),
        MethodChoice::Pyramid => Box::new(Pyramid::new(settings.pyramid)),
    }
}

fn too_few(name: &str) -> Error {
    Error::Invalid(format!("{name} needs at least 2 frames"))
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
    /// The frames that were fused (job indices, in order), the transform of each
    /// (reference to frame coordinates) and the region they cover.
    pub fused: Vec<usize>,
    pub fused_transforms: Vec<Transform>,
    pub crop: Rect,
    pub output: PathBuf,
}

pub struct GroupResult {
    pub output: PathBuf,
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

/// Builds the cache, aligns from it and classifies from that alignment.
/// A frame that cannot be decoded is dropped (with an event) and reported as
/// excluded with the decoder's message.
///
/// With `strict`, a frame that no link reaches fails the group with a reason
/// naming it (Q4); without it the frame is classified excluded.
fn prepare(
    job: &GroupJob,
    settings: &StackSettings,
    strict: bool,
    colour: bool,
    sink: &dyn EventSink<GroupEvent>,
    cancel: &CancelToken,
) -> Result<Prepared> {
    let preparing = |p: Progress| sink.send(GroupEvent::Preparing(p));
    let built = FrameCache::build_dropping_for(
        &job.frames,
        DecodeWorkers::threads(colour),
        colour,
        cancel,
        &preparing,
    )?;
    for (k, reason) in &built.dropped {
        sink.send(GroupEvent::FrameDropped {
            name: job.frames[*k].name().to_owned(),
            reason: reason.clone(),
        });
    }
    if built.kept.len() < 2 {
        return Err(too_few(&job.name));
    }
    let (cache, kept, dropped) = (Arc::new(built.cache), built.kept, built.dropped);
    let aligning = |p: Progress| sink.send(GroupEvent::Aligning(p));
    let aligned = StackAligner::align_cached(
        &cache,
        settings.transform,
        &settings.align,
        &aligning,
        cancel,
    )?;
    // SPEC_DEVIATION: a frame no link reaches fails the group (Q4) instead of being left out as excluded.
    // Reason: tests/stacking/pipeline.rs `unalignable_frame_fails_group_naming_the_frame` (unchanged criterion)
    // requires it; classification of such a frame (OUT-01 AC 4) still works through `classify_group`.
    if let Some(&k) = aligned.unreached.first()
        && (strict || cache.len() - aligned.unreached.len() < 2)
    {
        return Err(StackAligner::unreached_error(
            k,
            job.frames[kept[k]].name(),
            &aligned.why,
        ));
    }
    let checking = |p: Progress| sink.send(GroupEvent::Checking(p));
    let mut verdicts = classify_aligned_reporting(&cache, &aligned, &checking, cancel)?;
    // A frame no link reaches is excluded whatever the chain says.
    for &k in &aligned.unreached {
        let f = &mut verdicts.frames[k];
        if f.class != FrameClass::Excluded {
            f.class = FrameClass::Excluded;
            f.deciding = vec![MetricValue {
                metric: Metric::AlignmentFailed,
                value: 1.0,
                level: Level::Exclude,
            }];
        }
    }
    let included: Vec<usize> = (0..cache.len())
        .filter(|&k| verdicts.frames[k].class != FrameClass::Excluded)
        .collect();
    let analysis = in_job_order(job.frames.len(), &kept, &dropped, verdicts);
    sink.send(GroupEvent::Classified(analysis.clone()));
    Ok(Prepared {
        cache,
        kept,
        aligned,
        analysis,
        included,
    })
}

/// The analysis of the cache frames laid out per frame of the job; frames
/// that did not decode are excluded with the decoder's message.
fn in_job_order(
    jobs: usize,
    kept: &[usize],
    dropped: &[(usize, String)],
    cached: GroupAnalysis,
) -> GroupAnalysis {
    let mut frames: Vec<Option<FrameAnalysis>> = (0..jobs).map(|_| None).collect();
    for (&job, f) in kept.iter().zip(cached.frames) {
        frames[job] = Some(f);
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
        .map(|l| LinkMetrics {
            from: kept[l.from],
            to: kept[l.to],
            metrics: l.metrics,
        })
        .collect();
    GroupAnalysis {
        frames: frames
            .into_iter()
            .map(|f| f.expect("every frame is kept or dropped"))
            .collect(),
        links,
    }
}

/// Classifies the frames of a group the way processing does (cache, full
/// resolution alignment, classification from it), without fusing or writing.
/// Frames come back in the order of `job.frames`.
pub fn classify_group(
    job: &GroupJob,
    settings: &StackSettings,
    cancel: &CancelToken,
) -> Result<GroupAnalysis> {
    settings.validate()?;
    Ok(prepare(job, settings, false, false, &|_: GroupEvent| {}, cancel)?.analysis)
}

struct Resolved {
    /// Per member, reference to frame coordinates.
    transforms: Vec<Transform>,
    crop: Rect,
    /// Links computed to bridge frames that are not members.
    bridges: Vec<Link>,
}

/// Solves the chain over `members` (cache indices, ascending) alone: the
/// links that join two members, plus a full-resolution bridging link across
/// every place where a left-out frame separated two members (`known` holds
/// bridges computed earlier, which are reused).
fn resolve_chain(
    cache: &FrameCache,
    links: &[Link],
    known: &[Link],
    members: &[usize],
    settings: &StackSettings,
    cancel: &CancelToken,
) -> Result<Resolved> {
    let compact: HashMap<usize, usize> = members.iter().enumerate().map(|(c, &k)| (k, c)).collect();
    let mut usable: Vec<Link> = links
        .iter()
        .filter(|l| compact.contains_key(&l.from) && compact.contains_key(&l.to))
        .copied()
        .collect();
    let mut bridges = Vec::new();
    for w in members.windows(2) {
        let (i, j) = (w[0], w[1]);
        if usable.iter().any(|l| l.from == i && l.to == j) {
            continue;
        }
        if let Some(b) = known.iter().find(|l| l.from == i && l.to == j) {
            bridges.push(*b);
            continue;
        }
        cancel.check()?;
        let (a, b) = (cache.luma_plane(i), cache.luma_plane(j));
        match StackAligner::link(&a, &b, settings.transform, None, &settings.align, 0) {
            Ok(r) => bridges.push(Link {
                from: i,
                to: j,
                transform: r.transform,
            }),
            Err(Error::Cancelled) => return Err(Error::Cancelled),
            // The chain solver reports a frame that nothing reaches.
            Err(_) => {}
        }
    }
    usable.extend(bridges.iter().copied());
    let compact_links: Vec<Link> = usable
        .iter()
        .map(|l| Link {
            from: compact[&l.from],
            to: compact[&l.to],
            transform: l.transform,
        })
        .collect();
    let sizes: Vec<Size> = members.iter().map(|&k| cache.size(k)).collect();
    let solution = ChainSolver::solve(&compact_links, &sizes)?;
    let mut transforms = Vec::with_capacity(members.len());
    for (c, t) in solution.transforms.iter().enumerate() {
        match t {
            Some(t) => transforms.push(*t),
            None => {
                return Err(Error::Invalid(format!(
                    "frame {} could not be aligned to the others after the excluded frames were left out",
                    members[c]
                )));
            }
        }
    }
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

fn write_output(path: &Path, image: &Rgb16, cancel: &CancelToken) -> Result<()> {
    // The write cannot be interrupted; decide before it starts.
    cancel.check()?;
    let began = std::time::Instant::now();
    let result = TiffWriter::write(path, image, &IccProfile::srgb_primaries_bt709_curve());
    crate::fusion::timing::add(crate::fusion::timing::Stage::Write, began);
    result
}

/// Stacks one group into `<dir>/stacked/<first-stem>_stack[-N].tif` and
/// returns the path. Frames that fail to decode are dropped; the group fails
/// when fewer than 2 remain, when a frame cannot be aligned (the reason names
/// it) or when the output cannot be written. A cancelled group leaves no file.
pub fn process_group(
    job: &GroupJob,
    settings: &StackSettings,
    sink: &dyn EventSink<GroupEvent>,
    cancel: &CancelToken,
) -> Result<PathBuf> {
    process_group_with(job, settings, &*fusion_method(settings), sink, cancel)
}

/// [`process_group`] with a fusion method of the caller's choosing, for tools
/// that compare methods or regularisers; `settings` still drives alignment.
pub fn process_group_with(
    job: &GroupJob,
    settings: &StackSettings,
    method: &dyn FusionMethod,
    sink: &dyn EventSink<GroupEvent>,
    cancel: &CancelToken,
) -> Result<PathBuf> {
    Ok(process_group_full(job, settings, method, sink, cancel)?.output)
}

/// [`process_group_with`] that also returns what a re-fuse needs. Order
/// (design.md "Pipeline order per group"): cache, alignment from the cache,
/// classification from it, excluded frames left out and the chain solved
/// without them, fusion from the cache, TIFF.
pub fn process_group_full(
    job: &GroupJob,
    settings: &StackSettings,
    method: &dyn FusionMethod,
    sink: &dyn EventSink<GroupEvent>,
    cancel: &CancelToken,
) -> Result<GroupResult> {
    cancel.check()?;
    settings.validate()?;
    if job.frames.len() < 2 {
        return Err(too_few(&job.name));
    }
    // Fail early on an unwritable output directory, before minutes of work.
    std::fs::create_dir_all(job.dir.join("stacked"))?;
    let p = prepare(
        job,
        settings,
        true,
        method.needs_colour_cache(),
        sink,
        cancel,
    )?;
    if p.included.len() < 2 {
        return Err(Error::Invalid(format!(
            "{} has fewer than 2 frames left after the excluded ones are left out",
            job.name
        )));
    }
    let all_in = p.included.len() == p.cache.len();
    let (transforms, crop, bridges) = if all_in {
        let a = &p.aligned.alignment;
        (a.transforms.clone(), a.crop, Vec::new())
    } else {
        let r = resolve_chain(
            &p.cache,
            &p.aligned.links,
            &[],
            &p.included,
            settings,
            cancel,
        )?;
        (r.transforms, r.crop, r.bridges)
    };
    sink.send(GroupEvent::Cropped(crop));
    let frames = CachedFrames::new(
        p.cache.clone(),
        p.included.clone(),
        transforms.clone(),
        crop,
    );
    let fusing = |p: Progress| sink.send(GroupEvent::Fusing(p));
    let image = method.fuse(&frames, frames.size(), &fusing, cancel)?;
    let output = OutputPath::next_free(&job.dir, Path::new(job.frames[0].name()));
    write_output(&output, &image, cancel)?;
    let record = GroupRecord {
        frames: job.frames.clone(),
        kept: p.kept.clone(),
        alignment: p.aligned.alignment,
        links: p.aligned.links,
        bridges,
        analysis: p.analysis,
        fused: p.included.iter().map(|&k| p.kept[k]).collect(),
        fused_transforms: transforms,
        crop,
        output: output.clone(),
    };
    Ok(GroupResult { output, record })
}

/// Fuses the frames of `include` (indices into `record.frames`, ascending)
/// again from the kept links, without aligning the group: the included frames
/// are decoded into a new cache, the chain is solved over them and the TIFF of
/// the first run is overwritten.
pub fn refuse_group(
    record: &GroupRecord,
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
    if let Some(&bad) = include.iter().find(|j| !record.kept.contains(j)) {
        return Err(Error::Invalid(format!(
            "{} could not be decoded and cannot be included",
            record.frames[bad].name()
        )));
    }
    let sources: Vec<Arc<dyn FrameSource>> =
        include.iter().map(|&j| record.frames[j].clone()).collect();
    let preparing = |p: Progress| sink.send(GroupEvent::Preparing(p));
    let built = FrameCache::build_dropping_for(
        &sources,
        DecodeWorkers::threads(method.needs_colour_cache()),
        method.needs_colour_cache(),
        cancel,
        &preparing,
    )?;
    if let Some((k, reason)) = built.dropped.first() {
        return Err(Error::Invalid(format!(
            "{} cannot be decoded: {reason}",
            sources[*k].name()
        )));
    }
    let cache = Arc::new(built.cache);
    // Old cache index -> job index -> new cache index.
    let new_of_job: HashMap<usize, usize> =
        include.iter().enumerate().map(|(n, &j)| (j, n)).collect();
    let remap = |l: &Link| -> Option<Link> {
        Some(Link {
            from: *new_of_job.get(record.kept.get(l.from)?)?,
            to: *new_of_job.get(record.kept.get(l.to)?)?,
            transform: l.transform,
        })
    };
    let links: Vec<Link> = record.links.iter().filter_map(remap).collect();
    let known: Vec<Link> = record.bridges.iter().filter_map(remap).collect();
    let members: Vec<usize> = (0..cache.len()).collect();
    let r = resolve_chain(&cache, &links, &known, &members, settings, cancel)?;
    sink.send(GroupEvent::Cropped(r.crop));
    let frames = CachedFrames::new(cache.clone(), members, r.transforms, r.crop);
    let fusing = |p: Progress| sink.send(GroupEvent::Fusing(p));
    let image = method.fuse(&frames, frames.size(), &fusing, cancel)?;
    write_output(&record.output, &image, cancel)?;
    Ok(record.output.clone())
}
