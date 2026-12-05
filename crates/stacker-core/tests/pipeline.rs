//! The per-group pipeline on synthetic TIFF stacks in temp directories
//! (STK-02, STK-03, STK-04).

use stacker_core::Error;
use stacker_core::align::Alignment;
use stacker_core::align::model::Transform;
use stacker_core::align::resample::resample_strip;
use stacker_core::fusion::{AlignedFrames, FusionMethod, StripSpan};
use stacker_core::image::{Rect, Rgb16, Size, f32_to_u16};
use stacker_core::io::icc::srgb_primaries_bt709_curve;
use stacker_core::io::meta::FrameMeta;
use stacker_core::io::source::{FrameSource, MemorySource};
use stacker_core::jobs::{CancelToken, EventSink, Progress};
use stacker_core::library::GroupId;
use stacker_core::outlier::classify::FrameClass;
use stacker_core::stack::pipeline::{
    AlignedGroup, GroupEvent, GroupJob, process_group, process_group_full, refuse_group,
};
use stacker_core::stack::settings::StackSettings;
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack, corner_error};
use stacker_core::testkit::tiffcheck::read_tags;
use stacker_core_fixtures::TemporaryFolder;
use std::path::Path;
use std::sync::{Arc, Mutex};

// Light tests (the user ordered small data that validates the algorithm, not
// scale or memory): 480 x 360 instead of 800 x 600; shifts and crops scale.
const SIZE: Size = Size {
    width: 480,
    height: 360,
};

fn stack_with(transforms: Vec<Transform>, seed: u64) -> SynthStack {
    build_stack(&StackSpec {
        size: SIZE,
        frames: 4,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 1.2,
        transforms,
        seed,
    })
}

/// Frames that drift a little from one to the next, so the crop is smaller
/// than the frame.
fn drifting_stack() -> SynthStack {
    let centre = Transform::translation(240.0, 180.0);
    let transforms = (0..4)
        .map(|k| {
            let f = k as f64 / 3.0;
            Transform::translation(7.0 * f, -5.0 * f)
                .compose(&centre)
                .compose(&Transform::similarity(
                    1.0 + 0.02 * f,
                    (0.5 * f).to_radians(),
                    0.0,
                    0.0,
                ))
                .compose(&centre.inverse())
        })
        .collect();
    stack_with(transforms, 11)
}

fn job(dir: &Path, frames: Vec<Arc<dyn FrameSource>>) -> GroupJob {
    GroupJob {
        group: GroupId(1),
        name: "Group 1".into(),
        dir: dir.to_path_buf(),
        frames,
    }
}

#[derive(Default)]
struct Events(Mutex<Vec<GroupEvent>>);

impl EventSink<GroupEvent> for Events {
    fn send(&self, e: GroupEvent) {
        self.0.lock().unwrap().push(e);
    }
}

impl Events {
    fn all(&self) -> Vec<GroupEvent> {
        self.0.lock().unwrap().clone()
    }
}

#[test]
fn group_output_is_written_at_a4_path_with_crop_dimensions() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("pipe_path");
    let paths = TemporaryFolder::write_group_files(&drifting_stack(), &dir, "synth_", 1_000);
    let events = Events::default();
    let out = process_group(
        &job(&dir, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(out, dir.join("stacked").join("synth_00_stack.tif"));
    let crop = events
        .all()
        .into_iter()
        .find_map(|e| match e {
            GroupEvent::Cropped(r) => Some(r),
            _ => None,
        })
        .expect("the crop is reported");
    assert!(
        crop.width < SIZE.width && crop.height < SIZE.height,
        "drifting frames need a crop smaller than the frame: {crop:?}"
    );
    let tags = read_tags(&out).unwrap();
    assert_eq!((tags.width, tags.height), (crop.width, crop.height));
    assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(tags.samples_per_pixel, 3);
    assert_eq!(tags.compression, 8, "deflate");
    assert_eq!(tags.icc, Some(srgb_primaries_bt709_curve()));
    assert!(TemporaryFolder::stacked_outputs(&dir) == vec!["synth_00_stack.tif".to_string()]);
}

#[test]
fn rerun_never_overwrites_existing_output() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("pipe_rerun");
    let paths = TemporaryFolder::write_group_files(&stack_with(vec![], 3), &dir, "synth_", 1_000);
    let run = || {
        process_group(
            &job(&dir, TemporaryFolder::file_sources(&paths)),
            &StackSettings::default(),
            &Events::default(),
            &CancelToken::new(),
        )
        .unwrap()
    };
    let first = run();
    let before = std::fs::read(&first).unwrap();
    let second = run();
    assert_eq!(second, dir.join("stacked").join("synth_00_stack-2.tif"));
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
            data.extend(strip.data.iter().map(|&v| f32_to_u16(v)));
        }
        Rgb16::new(size.width, size.height, data)
    }
}

#[test]
fn aligned_pixels_are_interpolated_exactly_once() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = stack_with(vec![], 5);
    let frames: Vec<Arc<dyn FrameSource>> = stack
        .frames
        .iter()
        .map(|f| {
            Arc::new(MemorySource {
                name: f.name.clone(),
                meta: f.meta.clone(),
                image: f.image.clone(),
            }) as Arc<dyn FrameSource>
        })
        .collect();
    // Fractional transforms: interpolating twice would blur and shift.
    let transforms = vec![
        Transform::identity(),
        Transform::translation(3.37, -2.61),
        Transform::translation(-1.2, 4.9),
        Transform::identity(),
    ];
    let crop = Rect {
        x: 6,
        y: 7,
        width: 456,
        height: 342,
    };
    let alignment = Alignment {
        reference: 0,
        transforms: transforms.clone(),
        sizes: vec![SIZE; 4],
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
    let want = resample_strip(&stack.frames[1].image, &transforms[1], crop, 0, 342);
    let want: Vec<u16> = want.data.iter().map(|&v| f32_to_u16(v)).collect();
    assert_eq!(out.data, want);
}

/// A frame that cannot be decoded.
struct Undecodable(String);

impl FrameSource for Undecodable {
    fn name(&self) -> &str {
        &self.0
    }

    fn meta(&self) -> stacker_core::Result<FrameMeta> {
        Err(Error::Invalid("unreadable".into()))
    }

    fn decode(&self, _half_size: bool) -> stacker_core::Result<Rgb16> {
        Err(Error::Raw("simulated decoder failure".into()))
    }
}

#[test]
fn frame_decode_failure_in_batch_is_excluded_and_group_continues() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("pipe_decode_fail");
    let paths = TemporaryFolder::write_group_files(&stack_with(vec![], 7), &dir, "synth_", 1_000);
    let mut frames = TemporaryFolder::file_sources(&paths);
    frames[2] = Arc::new(Undecodable("synth_02.tif".into()));
    let events = Events::default();
    let out = process_group(
        &job(&dir, frames),
        &StackSettings::default(),
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    assert!(out.exists());
    let dropped: Vec<_> = events
        .all()
        .into_iter()
        .filter_map(|e| match e {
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

#[test]
fn unwritable_stacked_dir_fails_group_with_os_error() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("pipe_unwritable");
    let paths = TemporaryFolder::write_group_files(&stack_with(vec![], 7), &dir, "synth_", 1_000);
    // A file where the output directory must go.
    std::fs::write(dir.join("stacked"), b"in the way").unwrap();
    let err = process_group(
        &job(&dir, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &Events::default(),
        &CancelToken::new(),
    )
    .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("(os error"), "{text}");
    assert!(TemporaryFolder::stacked_outputs(&dir).is_empty());
}

#[test]
fn unalignable_frame_fails_group_naming_the_frame() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("pipe_unalignable");
    let good = stack_with(vec![], 7);
    let foreign = stack_with(vec![], 99);
    let mut stack = good;
    stack.frames[2].image = foreign.frames[2].image.clone();
    let paths = TemporaryFolder::write_group_files(&stack, &dir, "synth_", 1_000);
    let err = process_group(
        &job(&dir, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &Events::default(),
        &CancelToken::new(),
    )
    .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("synth_02.tif"), "{text}");
    assert!(TemporaryFolder::stacked_outputs(&dir).is_empty());
}

#[test]
fn cancelled_group_leaves_no_tiff_and_no_partial() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let dir = TemporaryFolder::create("pipe_cancel");
    let paths = TemporaryFolder::write_group_files(&stack_with(vec![], 3), &dir, "synth_", 1_000);
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    // Cancel once fusion is under way.
    let sink = move |e: GroupEvent| {
        if matches!(e, GroupEvent::Fusing(_)) {
            trigger.cancel();
        }
    };
    let result = process_group(
        &job(&dir, TemporaryFolder::file_sources(&paths)),
        &StackSettings::default(),
        &sink,
        &cancel,
    );
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(TemporaryFolder::stacked_outputs(&dir).is_empty());
}

/// The frame `BAD` is the foreign-scene frame (OUT-01), in the middle
/// of six frames that drift monotonically within the ranges of STK-02 AC 7.
const BAD: usize = 3;

fn memory_job(stack: &SynthStack, dir: &Path) -> GroupJob {
    let frames = stack
        .frames
        .iter()
        .map(|f| {
            Arc::new(MemorySource {
                name: f.name.clone(),
                meta: f.meta.clone(),
                image: f.image.clone(),
            }) as Arc<dyn FrameSource>
        })
        .collect();
    job(dir, frames)
}

/// Records the mean of every frame it is given; the frames carry a brightness
/// step of their own, so the mean tells which source each one is.
struct Fingerprints(Mutex<Vec<f64>>);

impl FusionMethod for Fingerprints {
    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        _sink: &dyn EventSink<Progress>,
        _cancel: &CancelToken,
    ) -> stacker_core::Result<Rgb16> {
        for k in 0..frames.len() {
            let strip = frames.open(k)?.strip(StripSpan {
                y0: 0,
                rows: size.height,
                load_y0: 0,
                load_rows: size.height,
            });
            let mean = strip.data.iter().map(|&v| v as f64).sum::<f64>() / strip.data.len() as f64;
            self.0.lock().unwrap().push(mean);
        }
        Rgb16::new(
            size.width,
            size.height,
            vec![0; size.width as usize * size.height as usize * 3],
        )
    }
}

/// Brightness step per frame, as a share of full scale.
const STEP: f64 = 4000.0 / 65535.0;

/// Zero-mean correlation, gradients and phase correlation ignore a gain and an
/// offset, so this does not change the classes; the means tell the frames apart.
fn with_brightness_steps(mut stack: SynthStack) -> SynthStack {
    for (k, f) in stack.frames.iter_mut().enumerate() {
        let data = f
            .image
            .data
            .iter()
            .map(|&v| (v as f64 * 0.6 + 4000.0 * k as f64) as u16)
            .collect();
        f.image = Arc::new(Rgb16::new(f.image.width, f.image.height, data).unwrap());
    }
    stack
}

#[test]
fn processing_leaves_excluded_frames_out_of_blend() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = with_brightness_steps(SynthStack::drifting_with_foreign_frame());
    let dir = TemporaryFolder::create("pipe_excluded_left_out");
    let events = Events::default();
    let spy = Fingerprints(Mutex::new(Vec::new()));
    stacker_core::stack::pipeline::process_group_with(
        &memory_job(&stack, &dir),
        &StackSettings::default(),
        &spy,
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    let classified: Vec<_> = events
        .all()
        .into_iter()
        .filter_map(|e| match e {
            GroupEvent::Classified(a) => Some(a),
            _ => None,
        })
        .collect();
    assert_eq!(classified.len(), 1, "one Classified event per group");
    let classes: Vec<FrameClass> = classified[0].frames.iter().map(|f| f.class).collect();
    let excluded: Vec<usize> = (0..classes.len())
        .filter(|&k| classes[k] == FrameClass::Excluded)
        .collect();
    assert_eq!(excluded, vec![BAD], "classes {classes:?}");
    // The fusion input holds every frame that is not excluded (included and
    // suspect alike) and not the excluded one.
    let means = spy.0.lock().unwrap().clone();
    let fused: Vec<usize> = means
        .iter()
        .map(|m| ((m - means[0]) / STEP).round() as usize)
        .collect();
    let want: Vec<usize> = (0..classes.len())
        .filter(|&k| classes[k] != FrameClass::Excluded)
        .collect();
    assert_eq!(fused, want, "means {means:?}");
}

#[test]
fn excluded_inner_frame_is_bridged_and_chain_resolved() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = SynthStack::drifting_with_foreign_frame();
    let dir = TemporaryFolder::create("pipe_bridged_chain");
    let done = process_group_full(
        &memory_job(&stack, &dir),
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
    for (i, &k) in record.fused.iter().enumerate() {
        let got = record.fused_transforms[i].compose(&record.fused_transforms[0].inverse());
        let want = truth[k].compose(&truth[first].inverse());
        let err = corner_error(&got, &want, SynthStack::SMALL_SIZE);
        assert!(err <= 0.5, "frame {k}: {err} px from the truth");
    }
}

#[test]
fn refuse_group_runs_no_alignment_and_fuses_reincluded_frame() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let stack = with_brightness_steps(SynthStack::drifting_with_foreign_frame());
    let dir = TemporaryFolder::create("pipe_refuse");
    let first = process_group_full(
        &memory_job(&stack, &dir),
        &StackSettings::default(),
        &PickFrame(0),
        &|_: GroupEvent| {},
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(first.record.fused, vec![0, 1, 2, 4, 5]);
    let before = std::fs::read(&first.output).unwrap();
    let events = Events::default();
    let spy = Fingerprints(Mutex::new(Vec::new()));
    let out = refuse_group(
        &first.record,
        &[0, 1, 2, 3, 4, 5],
        &StackSettings::default(),
        &spy,
        &events,
        &CancelToken::new(),
    )
    .unwrap();
    assert_eq!(out, first.output, "the same file");
    assert_ne!(std::fs::read(&out).unwrap(), before, "overwritten");
    assert_eq!(TemporaryFolder::stacked_outputs(&dir).len(), 1);
    let all = events.all();
    assert!(
        !all.iter()
            .any(|e| matches!(e, GroupEvent::Aligning(_) | GroupEvent::Classified(_))),
        "no alignment and no classification in a re-fuse: {all:?}"
    );
    assert!(all.iter().any(|e| matches!(e, GroupEvent::Preparing(_))));
    let means = spy.0.lock().unwrap().clone();
    let fused: Vec<usize> = means
        .iter()
        .map(|m| ((m - means[0]) / STEP).round() as usize)
        .collect();
    assert_eq!(
        fused,
        vec![0, 1, 2, 3, 4, 5],
        "the re-included frame is fused"
    );
}
