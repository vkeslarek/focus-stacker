//! Synthetic stacks and focus brackets that the integration tests share, and the image files they write.

use stacker_core::align::model::Transform;
use stacker_core::image::{Rgb16, Size};
use stacker_core::testkit::files;
use stacker_core::testkit::scene::{Scene, render};
use stacker_core::testkit::synth::{
    BandLayout, StackSpec, SynthStack, build_stack, write_stack_as_tiffs,
};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A synthetic focus bracket: frames of a scene with depth bands, each sharp in one band.
pub struct SyntheticBracket;

impl SyntheticBracket {
    /// The size of the shared stack. Light tests (the user ordered small data that validates the
    /// algorithm, not scale or memory): 640 x 427 instead of 1200 x 800.
    pub const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    /// The number of depth bands, and so of frames, of the shared stack.
    pub const BANDS: usize = 6;

    /// The spec of a stack of `frames` frames of `size` with diagonal depth bands.
    pub fn spec(size: Size, frames: usize) -> StackSpec {
        StackSpec {
            size,
            frames,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 2.0,
            transforms: vec![],
            seed: 31,
        }
    }

    /// The 640 x 427 stack with 6 diagonal depth bands (identity geometry).
    pub fn stack() -> &'static SynthStack {
        static STACK: OnceLock<SynthStack> = OnceLock::new();
        STACK.get_or_init(|| build_stack(&Self::spec(Self::SIZE, Self::BANDS)))
    }

    /// The size of the stacks of `from_seed`. Light tests: 480 x 360 instead of 800 x 600.
    pub const GROUP_SIZE: Size = Size {
        width: 480,
        height: 360,
    };

    /// The size of a bracket that `write_focus_bracket` writes.
    pub const FOCUS_BRACKET_SIZE: Size = Size {
        width: 320,
        height: 240,
    };

    /// A stack of 4 frames of `GROUP_SIZE` with diagonal depth bands, built from `seed`.
    pub fn from_seed(seed: u64) -> SynthStack {
        build_stack(&StackSpec {
            size: Self::GROUP_SIZE,
            frames: 4,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 1.2,
            transforms: vec![],
            seed,
        })
    }

    /// Two stacks of different scenes (seeds 3 and 4), built once for all tests.
    pub fn two_stacks() -> &'static (SynthStack, SynthStack) {
        static STACKS: OnceLock<(SynthStack, SynthStack)> = OnceLock::new();
        STACKS.get_or_init(|| (Self::from_seed(3), Self::from_seed(4)))
    }

    /// A frame of scene `seed`, 96 x 64 px.
    fn scene_frame(seed: u64) -> Rgb16 {
        render(
            &Scene::new(seed),
            Size {
                width: 96,
                height: 64,
            },
            &Transform::identity(),
        )
    }

    /// Writes `count` identical frames of one scene as `<prefix>N.png` into `folder`, one second apart
    /// from `base_time` on: they form one group. Returns the paths in order.
    pub fn write_identical_frames(
        folder: &Path,
        prefix: &str,
        count: usize,
        base_time: i64,
    ) -> Vec<PathBuf> {
        (0..count)
            .map(|index| {
                let path = folder.join(format!("{prefix}{index}.png"));
                files::write_image(&path, &Self::scene_frame(7)).unwrap();
                files::set_mtime(&path, base_time + index as i64).unwrap();
                path
            })
            .collect()
    }

    /// Writes one focus bracket of `frames` frames of scene `seed` into `folder`,
    /// capture times `start`, `start + 2`, ..., and returns its paths.
    pub fn write_focus_bracket(
        folder: &Path,
        seed: u64,
        frames: usize,
        start: i64,
        transforms: Vec<Transform>,
    ) -> Vec<PathBuf> {
        std::fs::create_dir_all(folder).unwrap();
        let stack = build_stack(&StackSpec {
            size: Self::FOCUS_BRACKET_SIZE,
            frames,
            bands: BandLayout::Vertical,
            blur_sigma_per_step: 1.5,
            transforms,
            seed,
        });
        let paths = write_stack_as_tiffs(&stack, folder).unwrap();
        for (index, path) in paths.iter().enumerate() {
            files::set_mtime(path, start + 2 * index as i64).unwrap();
        }
        paths
    }
}
