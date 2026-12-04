//! One group from frames to a TIFF: full-resolution alignment, fusion of the
//! aligned frames, export (design.md "stack").

use super::settings::{MethodChoice, StackSettings};
use crate::align::model::Transform;
use crate::align::resample::resample_strip;
use crate::align::{Alignment, WorkRes, align_stack_with};
use crate::fusion::dmap::fgs::FgsRegulariser;
use crate::fusion::dmap::{DepthMap, DepthMapParams};
use crate::fusion::pmax::Pyramid;
use crate::fusion::{AlignedFrame, AlignedFrames, FusionMethod, StripSpan};
use crate::image::{Rect, Rgb16, Size, StripF32};
use crate::io::icc::srgb_primaries_bt709_curve;
use crate::io::meta::FrameMeta;
use crate::io::output_path::output_path;
use crate::io::source::FrameSource;
use crate::io::tiff::write_tiff16;
use crate::jobs::{CancelToken, EventSink, Progress};
use crate::library::GroupId;
use crate::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
    /// Alignment has handled `done` of `total` frames.
    Aligning(Progress),
    /// The region every frame covers; the output has its size.
    Cropped(Rect),
    /// Fusion has finished `done` of `total` steps.
    Fusing(Progress),
    /// A frame that could not be decoded was left out of the group.
    FrameDropped { name: String, reason: String },
}

/// A frame that remembers the message of its last failed decode.
struct Tracked {
    inner: Arc<dyn FrameSource>,
    failure: Mutex<Option<String>>,
}

impl FrameSource for Tracked {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn meta(&self) -> Result<FrameMeta> {
        self.inner.meta()
    }

    fn decode(&self, half_size: bool) -> Result<Rgb16> {
        let result = self.inner.decode(half_size);
        if let Err(e) = &result
            && !matches!(e, Error::Cancelled)
            && let Ok(mut slot) = self.failure.lock()
        {
            *slot = Some(e.to_string());
        }
        result
    }
}

struct DecodedFrame {
    image: Rgb16,
    transform: Transform,
    crop: Rect,
}

impl AlignedFrame for DecodedFrame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        resample_strip(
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

/// Aligns the frames; a frame that fails to decode is dropped (with an event)
/// and the alignment restarts without it.
fn align_dropping_undecodable(
    job: &GroupJob,
    settings: &StackSettings,
    sink: &dyn EventSink<GroupEvent>,
    cancel: &CancelToken,
) -> Result<(Vec<Arc<dyn FrameSource>>, Alignment)> {
    let mut active: Vec<Arc<Tracked>> = job
        .frames
        .iter()
        .map(|f| {
            Arc::new(Tracked {
                inner: f.clone(),
                failure: Mutex::new(None),
            })
        })
        .collect();
    let progress = |p: Progress| sink.send(GroupEvent::Aligning(p));
    loop {
        if active.len() < 2 {
            return Err(too_few(&job.name));
        }
        let refs: Vec<&dyn FrameSource> = active.iter().map(|f| &**f as &dyn FrameSource).collect();
        match align_stack_with(
            &refs,
            settings.transform,
            WorkRes::Full,
            &settings.align,
            &progress,
            cancel,
        ) {
            Ok(alignment) => {
                let frames = active.into_iter().map(|f| f as Arc<dyn FrameSource>);
                return Ok((frames.collect(), alignment));
            }
            Err(e) => {
                let failed = |f: &Arc<Tracked>| f.failure.lock().is_ok_and(|s| s.is_some());
                if matches!(e, Error::Cancelled) || !active.iter().any(failed) {
                    return Err(e);
                }
                active.retain(|f| {
                    let reason = f.failure.lock().ok().and_then(|s| s.clone());
                    if let Some(reason) = reason {
                        sink.send(GroupEvent::FrameDropped {
                            name: f.name().to_owned(),
                            reason,
                        });
                        false
                    } else {
                        true
                    }
                });
            }
        }
    }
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
    cancel.check()?;
    settings.validate()?;
    if job.frames.len() < 2 {
        return Err(too_few(&job.name));
    }
    // Fail early on an unwritable output directory, before minutes of work.
    std::fs::create_dir_all(job.dir.join("stacked"))?;
    let (frames, alignment) = align_dropping_undecodable(job, settings, sink, cancel)?;
    let group = AlignedGroup::new(frames, &alignment);
    sink.send(GroupEvent::Cropped(alignment.crop));
    let fusing = |p: Progress| sink.send(GroupEvent::Fusing(p));
    let image = method.fuse(&group, group.size(), &fusing, cancel)?;
    // The write cannot be interrupted; decide before it starts.
    cancel.check()?;
    let path = output_path(&job.dir, Path::new(job.frames[0].name()));
    write_tiff16(&path, &image, &srgb_primaries_bt709_curve())?;
    Ok(path)
}
