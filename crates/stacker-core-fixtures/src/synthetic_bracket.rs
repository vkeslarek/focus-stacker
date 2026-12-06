//! Synthetic stacks and focus brackets that the integration tests share, and the image files they write.

use stacker_core::align::model::Transform;
use stacker_core::image::{Rgb16, Size};
use stacker_core::testkit::files::TestFiles;
use stacker_core::testkit::scene::Scene;
use stacker_core::testkit::synthetic::{BandLayout, StackDescription, SyntheticStack};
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
    pub fn description(size: Size, frames: usize) -> StackDescription {
        StackDescription {
            size,
            frames,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 2.0,
            transforms: vec![],
            seed: 31,
        }
    }

    /// The 640 x 427 stack with 6 diagonal depth bands (identity geometry).
    pub fn stack() -> &'static SyntheticStack {
        static STACK: OnceLock<SyntheticStack> = OnceLock::new();
        STACK.get_or_init(|| SyntheticStack::build(&Self::description(Self::SIZE, Self::BANDS)))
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
    pub fn from_seed(seed: u64) -> SyntheticStack {
        SyntheticStack::build(&StackDescription {
            size: Self::GROUP_SIZE,
            frames: 4,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 1.2,
            transforms: vec![],
            seed,
        })
    }

    /// Two stacks of different scenes (seeds 3 and 4), built once for all tests.
    pub fn two_stacks() -> &'static (SyntheticStack, SyntheticStack) {
        static STACKS: OnceLock<(SyntheticStack, SyntheticStack)> = OnceLock::new();
        STACKS.get_or_init(|| (Self::from_seed(3), Self::from_seed(4)))
    }

    /// A frame of scene `seed`, 96 x 64 px.
    fn scene_frame(seed: u64) -> Rgb16 {
        Scene::render(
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
                TestFiles::write_image(&path, &Self::scene_frame(7)).unwrap();
                TestFiles::set_modified_time(&path, base_time + index as i64).unwrap();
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
        let stack = SyntheticStack::build(&StackDescription {
            size: Self::FOCUS_BRACKET_SIZE,
            frames,
            bands: BandLayout::Vertical,
            blur_sigma_per_step: 1.5,
            transforms,
            seed,
        });
        let paths = stack.write_as_tiffs(folder).unwrap();
        for (index, path) in paths.iter().enumerate() {
            TestFiles::set_modified_time(path, start + 2 * index as i64).unwrap();
        }
        paths
    }
}
