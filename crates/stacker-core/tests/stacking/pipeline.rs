//! The per-group pipeline on synthetic TIFF stacks in temp directories
//! (STK-02, STK-03, STK-04).

use stacker_core::Error;
use stacker_core::align::Alignment;
use stacker_core::align::model::Transform;
use stacker_core::align::resample::Resampler;
use stacker_core::fusion::{AlignedFrames, FusionMethod, StripSpan};
use stacker_core::image::{Rectangle, Rgb16, Size};
use stacker_core::io::icc::IccProfile;
use stacker_core::io::metadata::FrameMetadata;
use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::{CancelToken, EventSink, Progress};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::stack::pipeline::{AlignedGroup, GroupEvent, GroupJob, GroupPipeline};
use stacker_core::stack::settings::StackSettings;
use stacker_core::testkit::synthetic::{
    BandLayout, ImageMetrics, StackDescription, SyntheticStack,
};
use stacker_core::testkit::tiff_check::TiffTags;
use stacker_core_fixtures::{GroupJobBuilder, TemporaryFolder};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// The sizes, stacks and jobs the pipeline tests build.
struct PipelineStack;

impl PipelineStack {
    /// The size of the frames. Light tests (the user ordered small data that validates the
    /// algorithm, not scale or memory): 480 x 360 instead of 800 x 600; shifts and crops scale.
    const SIZE: Size = Size {
        width: 480,
        height: 360,
    };

    /// The frame `BAD` is the foreign-scene frame (OUT-01), in the middle of six frames that
    /// drift monotonically within the ranges of STK-02 AC 7.
    const BAD: usize = 3;

    /// Brightness step per frame, as a share of full scale.
    const STEP: f64 = 4000.0 / 65535.0;

    /// A stack of four frames of `SIZE` with the given true `transforms` and `seed`.
    fn stack_with(transforms: Vec<Transform>, seed: u64) -> SyntheticStack {
        SyntheticStack::build(&StackDescription {
            size: Self::SIZE,
            frames: 4,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 1.2,
            transforms,
            seed,
        })
    }

    /// Frames that drift a little from one to the next, so the crop is smaller than the frame.
    fn drifting_stack() -> SyntheticStack {
        let centre = Transform::translation(240.0, 180.0);
        let transforms = (0..4)
            .map(|index| {
                let drift = index as f64 / 3.0;
                Transform::translation(7.0 * drift, -5.0 * drift)
                    .compose(&centre)
                    .compose(&Transform::similarity(
                        1.0 + 0.02 * drift,
                        (0.5 * drift).to_radians(),
                        0.0,
                        0.0,
                    ))
                    .compose(&centre.inverse())
            })
            .collect();
        Self::stack_with(transforms, 11)
    }

    /// The frames of `stack` as in-memory frame sources.
    fn memory_sources(stack: &SyntheticStack) -> Vec<Arc<dyn FrameSource>> {
        stack
            .frames
            .iter()
            .map(|frame| {
                Arc::new(MemorySource {
                    name: frame.name.clone(),
                    metadata: frame.metadata.clone(),
                    image: frame.image.clone(),
                }) as Arc<dyn FrameSource>
            })
            .collect()
    }

    /// The group job of `stack` held in memory, with `directory` as its output folder.
    fn memory_job(stack: &SyntheticStack, directory: &Path) -> GroupJob {
        GroupJobBuilder::for_frames(directory, Self::memory_sources(stack))
    }

    /// `stack` with a brightness step per frame. Zero-mean correlation, gradients and phase
    /// correlation ignore a gain and an offset, so this does not change the classes; the means
    /// tell the frames apart.
    fn with_brightness_steps(mut stack: SyntheticStack) -> SyntheticStack {
        for (index, frame) in stack.frames.iter_mut().enumerate() {
            let data = frame
                .image
                .data
                .iter()
                .map(|&value| (value as f64 * 0.6 + 4000.0 * index as f64) as u16)
                .collect();
            frame.image =
                Arc::new(Rgb16::new(frame.image.width, frame.image.height, data).unwrap());
        }
        stack
    }
}

/// Collects the events of one group run.
#[derive(Default)]
struct Events(Mutex<Vec<GroupEvent>>);

impl EventSink<GroupEvent> for Events {
    fn send(&self, event: GroupEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl Events {
    /// Every event collected so far, in order.
    fn all(&self) -> Vec<GroupEvent> {
        self.0.lock().unwrap().clone()
    }
}

/// A group writes `stacked/<first frame stem>_stack.tif` (rule A4), as a 16-bit deflate TIFF with the ICC profile and the size of the crop, which is smaller than the frame for drifting frames.
#[test]
fn group_output_is_written_at_a4_path_with_crop_dimensions() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("pipe_path");
    let paths = TemporaryFolder::write_group_files(
        &PipelineStack::drifting_stack(),
        &directory,
        "synth_",
        1_000,
    );
    let events = Events::default();
    let out = GroupPipeline::process(
        &GroupJobBuilder::for_frames(&directory, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(out, directory.join("stacked").join("synth_00_stack.tif"));
    let crop = events
        .all()
        .into_iter()
        .find_map(|event| match event {
            GroupEvent::Cropped(rectangle) => Some(rectangle),
            _ => None,
        })
        .expect("the crop is reported");
    assert!(
        crop.width < PipelineStack::SIZE.width && crop.height < PipelineStack::SIZE.height,
        "drifting frames need a crop smaller than the frame: {crop:?}"
    );
    let tags = TiffTags::read(&out).unwrap();
    assert_eq!((tags.width, tags.height), (crop.width, crop.height));
    assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(tags.samples_per_pixel, 3);
    assert_eq!(tags.compression, 8, "deflate");
    assert_eq!(tags.icc, Some(IccProfile::srgb_primaries_bt709_curve()));
    assert!(TemporaryFolder::stacked_outputs(&directory) == vec!["synth_00_stack.tif".to_string()]);
}

/// Running a group again writes a new file with the next numeric suffix and leaves the first output unchanged.
#[test]
fn rerun_never_overwrites_existing_output() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("pipe_rerun");
    let paths = TemporaryFolder::write_group_files(
        &PipelineStack::stack_with(vec![], 3),
        &directory,
        "synth_",
        1_000,
    );
    let run = || {
        GroupPipeline::process(
            &GroupJobBuilder::for_frames(&directory, TemporaryFolder::file_sources(&paths)),
            &StackSettings::default(),
            &Events::default(),
            &CancelToken::new(),
        )
        .unwrap()
    };
    let first = run();
    let before = std::fs::read(&first).unwrap();
    let second = run();
    assert_eq!(
        second,
        directory.join("stacked").join("synth_00_stack-2.tif")
    );
    assert!(second.exists());
    assert_eq!(std::fs::read(&first).unwrap(), before);
}

/// Takes frame `k` whole: the case of a pixel where one frame has weight 1.
struct PickFrame(usize);

impl FusionMethod for PickFrame {
    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        _sink: &dyn EventSink<Progress>,
        _cancel: &CancelToken,
    ) -> stacker_core::Result<Rgb16> {
        let frame = frames.open(self.0)?;
        let mut data = Vec::new();
        // Two strips, to cover the strip offsets of the resampling.
        let half = size.height / 2;
        for (y0, rows) in [(0, half), (half, size.height - half)] {
            let strip = frame.strip(StripSpan {
                y0,
                rows,
                load_y0: y0,
                load_rows: rows,
            });
            data.extend(strip.data.iter().map(|&value| Rgb16::code_from_unit(value)));
        }
        Rgb16::new(size.width, size.height, data)
    }
}

/// An aligned frame read through the group is one bicubic resample of the decoded frame with its transform, so fractional transforms are not resampled twice.
#[test]
fn aligned_pixels_are_interpolated_exactly_once() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = PipelineStack::stack_with(vec![], 5);
    let frames = PipelineStack::memory_sources(&stack);
    // Fractional transforms: interpolating twice would blur and shift.
    let transforms = vec![
        Transform::identity(),
        Transform::translation(3.37, -2.61),
        Transform::translation(-1.2, 4.9),
        Transform::identity(),
    ];
    let crop = Rectangle {
        x: 6,
        y: 7,
        width: 456,
        height: 342,
    };
    let alignment = Alignment {
        reference: 0,
        transforms: transforms.clone(),
        sizes: vec![PipelineStack::SIZE; 4],
        crop,
        pairs: vec![],
    };
    let group = AlignedGroup::new(frames, &alignment);
    assert_eq!(
        group.size(),
        Size {
            width: 456,
            height: 342
        }
    );
    let out = PickFrame(1)
        .fuse(&group, group.size(), &|_: Progress| {}, &CancelToken::new())
        .unwrap();
    // One bicubic resample of the decoded frame with its transform, rounded.
    let want = Resampler::strip(&stack.frames[1].image, &transforms[1], crop, 0, 342);
    let want: Vec<u16> = want
        .data
        .iter()
        .map(|&value| Rgb16::code_from_unit(value))
        .collect();
    assert_eq!(out.data, want);
}

/// A frame that cannot be decoded.
struct Undecodable(String);

impl FrameSource for Undecodable {
    fn name(&self) -> &str {
        &self.0
    }

    fn metadata(&self) -> stacker_core::Result<FrameMetadata> {
        Err(Error::Invalid("unreadable".into()))
    }

    fn decode(&self, _half_size: bool) -> stacker_core::Result<Rgb16> {
        Err(Error::Raw("simulated decoder failure".into()))
    }
}

/// A frame that fails to decode is dropped with the decoder reason, and the group still writes its output.
#[test]
fn frame_decode_failure_in_batch_is_excluded_and_group_continues() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("pipe_decode_fail");
    let paths = TemporaryFolder::write_group_files(
        &PipelineStack::stack_with(vec![], 7),
        &directory,
        "synth_",
        1_000,
    );
    let mut frames = TemporaryFolder::file_sources(&paths);
    frames[2] = Arc::new(Undecodable("synth_02.tif".into()));
    let events = Events::default();
    let out = GroupPipeline::process(
        &GroupJobBuilder::for_frames(&directory, frames),
        &StackSettings::default(),
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    assert!(out.exists());
    let dropped: Vec<_> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            GroupEvent::FrameDropped { name, reason } => Some((name, reason)),
            _ => None,
        })
        .collect();
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].0, "synth_02.tif");
    assert!(
        dropped[0].1.contains("simulated decoder failure"),
        "{}",
        dropped[0].1
    );
}

/// A group whose output folder cannot be created fails with the operating system error and writes no output.
#[test]
fn unwritable_stacked_directory_fails_group_with_os_error() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("pipe_unwritable");
    let paths = TemporaryFolder::write_group_files(
        &PipelineStack::stack_with(vec![], 7),
        &directory,
        "synth_",
        1_000,
    );
    // A file where the output directory must go.
    std::fs::write(directory.join("stacked"), b"in the way").unwrap();
    let error = GroupPipeline::process(
        &GroupJobBuilder::for_frames(&directory, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &Events::default(),
        &CancelToken::new(),
    )
    .unwrap_err();
    let text = error.to_string();
    assert!(text.contains("(os error"), "{text}");
    assert!(TemporaryFolder::stacked_outputs(&directory).is_empty());
}

/// A frame from another scene fails the group with an error that names the frame, and writes no output.
#[test]
fn unalignable_frame_fails_group_naming_the_frame() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("pipe_unalignable");
    let good = PipelineStack::stack_with(vec![], 7);
    let foreign = PipelineStack::stack_with(vec![], 99);
    let mut stack = good;
    stack.frames[2].image = foreign.frames[2].image.clone();
    let paths = TemporaryFolder::write_group_files(&stack, &directory, "synth_", 1_000);
    let error = GroupPipeline::process(
        &GroupJobBuilder::for_frames(&directory, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &Events::default(),
        &CancelToken::new(),
    )
    .unwrap_err();
    let text = error.to_string();
    assert!(text.contains("synth_02.tif"), "{text}");
    assert!(TemporaryFolder::stacked_outputs(&directory).is_empty());
}

/// A group cancelled once fusion is under way fails with `Error::Cancelled` and leaves neither a TIFF nor a partial file.
#[test]
fn cancelled_group_leaves_no_tiff_and_no_partial() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("pipe_cancel");
    let paths = TemporaryFolder::write_group_files(
        &PipelineStack::stack_with(vec![], 3),
        &directory,
        "synth_",
        1_000,
    );
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    // Cancel once fusion is under way.
    let sink = move |event: GroupEvent| {
        if matches!(event, GroupEvent::Fusing(_)) {
            trigger.cancel();
        }
    };
    let result = GroupPipeline::process(
        &GroupJobBuilder::for_frames(&directory, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &sink,
        &cancel,
    );
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(TemporaryFolder::stacked_outputs(&directory).is_empty());
}

/// Records the mean of every frame it is given; the frames carry a brightness
/// step of their own, so the mean tells which source each one is.
struct Fingerprints(Mutex<Vec<f64>>);

impl Fingerprints {
    /// A recorder that has seen no frame yet.
    fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// The mean of every frame recorded so far, in the order they were fused.
    fn means(&self) -> Vec<f64> {
        self.0.lock().unwrap().clone()
    }

    /// The source index of each recorded frame, read from its brightness step relative to
    /// the first one.
    fn source_indices(means: &[f64]) -> Vec<usize> {
        means
            .iter()
            .map(|mean| ((mean - means[0]) / PipelineStack::STEP).round() as usize)
            .collect()
    }
}

impl FusionMethod for Fingerprints {
    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        _sink: &dyn EventSink<Progress>,
        _cancel: &CancelToken,
    ) -> stacker_core::Result<Rgb16> {
        for frame_index in 0..frames.frame_count() {
            let strip = frames.open(frame_index)?.strip(StripSpan {
                y0: 0,
                rows: size.height,
                load_y0: 0,
                load_rows: size.height,
            });
            let mean =
                strip.data.iter().map(|&value| value as f64).sum::<f64>() / strip.data.len() as f64;
            self.0.lock().unwrap().push(mean);
        }
        Rgb16::new(
            size.width,
            size.height,
            vec![0; size.width as usize * size.height as usize * 3],
        )
    }
}

/// The fusion receives every frame that is not excluded, and the foreign-scene frame is the only one excluded (OUT-01).
#[test]
fn processing_leaves_excluded_frames_out_of_blend() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = PipelineStack::with_brightness_steps(SyntheticStack::drifting_with_foreign_frame());
    let directory = TemporaryFolder::create("pipe_excluded_left_out");
    let events = Events::default();
    let recorder = Fingerprints::new();
    GroupPipeline::process_with(
        &PipelineStack::memory_job(&stack, &directory),
        &StackSettings::default(),
        &recorder,
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    let classified: Vec<_> = events
        .all()
        .into_iter()
        .filter_map(|event| match event {
            GroupEvent::Classified(analysis) => Some(analysis),
            _ => None,
        })
        .collect();
    assert_eq!(classified.len(), 1, "one Classified event per group");
    let classes: Vec<FrameClass> = classified[0]
        .frames
        .iter()
        .map(|frame| frame.class)
        .collect();
    let excluded: Vec<usize> = (0..classes.len())
        .filter(|&frame_index| classes[frame_index] == FrameClass::Excluded)
        .collect();
    assert_eq!(excluded, vec![PipelineStack::BAD], "classes {classes:?}");
    // The fusion input holds every frame that is not excluded (included and
    // suspect alike) and not the excluded one.
    let means = recorder.means();
    let fused = Fingerprints::source_indices(&means);
    let want: Vec<usize> = (0..classes.len())
        .filter(|&frame_index| classes[frame_index] != FrameClass::Excluded)
        .collect();
    assert_eq!(fused, want, "means {means:?}");
}

/// An excluded inner frame is left out of the fusion, the alignment chain is bridged across the gap, and the remaining transforms stay within half a pixel of the truth (OUT-01).
#[test]
fn excluded_inner_frame_is_bridged_and_chain_resolved() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = SyntheticStack::drifting_with_foreign_frame();
    let directory = TemporaryFolder::create("pipe_bridged_chain");
    let done = GroupPipeline::process_full(
        &PipelineStack::memory_job(&stack, &directory),
        &StackSettings::default(),
        &PickFrame(0),
        &|_: GroupEvent| {},
        &CancelToken::new(),
    )
    .unwrap();
    let record = done.record;
    assert_eq!(
        record.fused,
        vec![0, 1, 2, 4, 5],
        "the middle frame is left out"
    );
    // A link across the gap was added, since no link joined 2 and 4 directly
    // unless the alignment had computed one.
    let truth = &stack.true_transforms;
    let first = record.fused[0];
    for (position, &frame_index) in record.fused.iter().enumerate() {
        let got = record.fused_transforms[position].compose(&record.fused_transforms[0].inverse());
        let want = truth[frame_index].compose(&truth[first].inverse());
        let error = ImageMetrics::corner_error(&got, &want, SyntheticStack::SMALL_SIZE);
        assert!(
            error <= 0.5,
            "frame {frame_index}: {error} px from the truth"
        );
    }
}

/// Fusing a finished group again with another selection overwrites its output without aligning or classifying again, and fuses a frame that was re-included.
#[test]
fn refuse_group_runs_no_alignment_and_fuses_reincluded_frame() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = PipelineStack::with_brightness_steps(SyntheticStack::drifting_with_foreign_frame());
    let directory = TemporaryFolder::create("pipe_refuse");
    let first = GroupPipeline::process_full(
        &PipelineStack::memory_job(&stack, &directory),
        &StackSettings::default(),
        &PickFrame(0),
        &|_: GroupEvent| {},
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(first.record.fused, vec![0, 1, 2, 4, 5]);
    let before = std::fs::read(&first.output).unwrap();
    let events = Events::default();
    let recorder = Fingerprints::new();
    let out = first
        .record
        .refuse(
            &[0, 1, 2, 3, 4, 5],
            &StackSettings::default(),
            &recorder,
            &events,
            &CancelToken::new(),
        )
        .unwrap();
    assert_eq!(out, first.output, "the same file");
    assert_ne!(std::fs::read(&out).unwrap(), before, "overwritten");
    assert_eq!(TemporaryFolder::stacked_outputs(&directory).len(), 1);
    let all = events.all();
    assert!(
        !all.iter()
            .any(|event| matches!(event, GroupEvent::Aligning(_) | GroupEvent::Classified(_))),
        "no alignment and no classification in a re-fuse: {all:?}"
    );
    assert!(
        all.iter()
            .any(|event| matches!(event, GroupEvent::Preparing(_)))
    );
    let means = recorder.means();
    let fused = Fingerprints::source_indices(&means);
    assert_eq!(
        fused,
        vec![0, 1, 2, 3, 4, 5],
        "the re-included frame is fused"
    );
}
