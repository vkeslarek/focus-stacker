//! Output fingerprints (KEEP-01): the synthetic pipeline's results are compared with reference
//! data kept in `tests/data/fingerprints/`, within measured tolerances.
//!
//! The images are compared block by block (the mean of every 8x8 block and channel), and the
//! alignment by its reference frame, its crop and where each transform moves the four corners of
//! a frame. They are not compared bit for bit: OpenCV chooses its code (SSE, AVX2, AVX-512) by
//! the CPU it runs on, so the same input gives results that differ in the last digits from one
//! machine to the next. A change in the output that is bigger than that noise (another parameter,
//! another algorithm) still fails the tests. The references were taken from the output of the
//! baseline commit 825bc90, which the code at the time of the change reproduced bit for bit.

use stacker_core::align::model::{Point, Transform, TransformMode};
use stacker_core::align::{Alignment, StackAligner, WorkResolution};
use stacker_core::image::{Rectangle, Rgb16};
use stacker_core::io::raster::RasterDecoder;
use stacker_core::io::source::FrameSource;
use stacker_core::jobs::{CancelToken, EventSink, Progress};
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::{GroupEvent, GroupJob, GroupPipeline};
use stacker_core::stack::settings::{MethodChoice, StackSettings};
use stacker_core::testkit::heavy::HeavyTest;
use stacker_core::testkit::synthetic::{Drift, SyntheticStack};
use stacker_core_fixtures::TemporaryFolder;

/// The mean of every 8x8 block of an image, per channel: the reference form of an output image.
struct BlockMeans {
    /// Pixels per row of the image.
    width: u32,
    /// Rows of the image.
    height: u32,
    /// The means in 16-bit sample units: block row by block row, per block red, green, blue.
    means: Vec<f64>,
}

/// The block that differs most between two images.
struct BlockDifference {
    /// The absolute difference of the two means, in 16-bit sample units.
    amount: f64,
    /// Block column of the block.
    block_column: usize,
    /// Block row of the block.
    block_row: usize,
    /// The channel, 0 for red, 1 for green, 2 for blue.
    channel: usize,
}

impl BlockMeans {
    /// Pixels along one edge of a block; the blocks at the right and bottom edges are partial.
    const BLOCK_EDGE: u32 = 8;
    /// Samples per pixel.
    const CHANNELS: usize = 3;
    /// The largest difference, in 16-bit sample units (0..65535), that two block means may have.
    /// Observed: 0.0005 on the machine of the reference (the rounding of the reference file),
    /// and at worst 0.797 (depth map) and 0.859 (pyramid) with `OPENCV_CPU_DISABLE` turning off
    /// AVX2, AVX, FMA3 and FP16. Four times the worst, rounded up, is 4, which is 0.006% of full
    /// scale.
    const BLOCK_TOLERANCE: f64 = 4.0;

    /// The block means of `image`.
    fn of_image(image: &Rgb16) -> Self {
        let columns = image.width.div_ceil(Self::BLOCK_EDGE);
        let rows = image.height.div_ceil(Self::BLOCK_EDGE);
        let mut means = Vec::new();
        for block_row in 0..rows {
            for block_column in 0..columns {
                for channel in 0..Self::CHANNELS {
                    means.push(Self::block_mean(image, block_column, block_row, channel));
                }
            }
        }
        BlockMeans {
            width: image.width,
            height: image.height,
            means,
        }
    }

    /// The mean of one channel over one block of `image`.
    fn block_mean(image: &Rgb16, block_column: u32, block_row: u32, channel: usize) -> f64 {
        let left = block_column * Self::BLOCK_EDGE;
        let top = block_row * Self::BLOCK_EDGE;
        let right = (left + Self::BLOCK_EDGE).min(image.width);
        let bottom = (top + Self::BLOCK_EDGE).min(image.height);
        let mut sum = 0u64;
        for row in top..bottom {
            for column in left..right {
                let index = (row * image.width + column) as usize * Self::CHANNELS + channel;
                sum += u64::from(image.data[index]);
            }
        }
        sum as f64 / f64::from((right - left) * (bottom - top))
    }

    /// The reference read from the text of a reference file: a `width` line, a `height` line,
    /// then one line per block row with `red,green,blue` for each block, separated by spaces.
    fn parse(text: &str) -> Self {
        let mut lines = text.lines();
        let width = Self::labelled_number(lines.next(), "width");
        let height = Self::labelled_number(lines.next(), "height");
        let means: Vec<f64> = lines
            .flat_map(str::split_whitespace)
            .flat_map(|block| block.split(','))
            .map(|value| value.parse().expect("a block mean is a number"))
            .collect();
        BlockMeans {
            width,
            height,
            means,
        }
    }

    /// The number of a `label number` line.
    fn labelled_number(line: Option<&str>, label: &str) -> u32 {
        let line = line.expect("the reference file has its size lines");
        line.strip_prefix(label)
            .expect("the size line has its label")
            .trim()
            .parse()
            .expect("the size is a number")
    }

    /// The block that differs most from `actual`, for two images of the same size.
    fn worst_difference(&self, actual: &BlockMeans) -> BlockDifference {
        let columns = self.width.div_ceil(Self::BLOCK_EDGE) as usize;
        let mut worst = BlockDifference {
            amount: 0.0,
            block_column: 0,
            block_row: 0,
            channel: 0,
        };
        for (index, (expected, found)) in self.means.iter().zip(&actual.means).enumerate() {
            let amount = (expected - found).abs();
            if amount > worst.amount {
                let block = index / Self::CHANNELS;
                worst = BlockDifference {
                    amount,
                    block_column: block % columns,
                    block_row: block / columns,
                    channel: index % Self::CHANNELS,
                };
            }
        }
        worst
    }

    /// Fails unless `actual` has the size of the reference and every block mean is within
    /// [`Self::BLOCK_TOLERANCE`] of it.
    fn check_against(&self, actual: &BlockMeans) {
        assert_eq!(
            (actual.width, actual.height),
            (self.width, self.height),
            "the output size differs from the reference"
        );
        assert_eq!(
            actual.means.len(),
            self.means.len(),
            "the number of blocks differs from the reference"
        );
        let worst = self.worst_difference(actual);
        assert!(
            worst.amount <= Self::BLOCK_TOLERANCE,
            "block (column {}, row {}) differs by {:.3} in channel {}; the tolerance is {}",
            worst.block_column,
            worst.block_row,
            worst.amount,
            worst.channel,
            Self::BLOCK_TOLERANCE
        );
    }
}

/// The reference frame, the crop and the transforms of an alignment.
struct AlignmentReference {
    /// The index of the reference frame.
    reference: usize,
    /// The crop, as read from the file.
    crop: Rectangle,
    /// Per frame, reference to frame coordinates.
    transforms: Vec<Transform>,
}

impl AlignmentReference {
    /// The largest difference, in pixels, that a crop edge may have. Observed: 0 on the machine
    /// of the reference and with the OpenCV CPU features turned off. Crop edges are whole
    /// pixels, so one pixel is the smallest tolerance that is not an exact match.
    const CROP_TOLERANCE: f64 = 1.0;
    /// The largest distance, in pixels, between where a transform and its reference move a
    /// corner of the frame. Observed: 0 on the machine of the reference, and at worst 0.0021
    /// with `OPENCV_CPU_DISABLE` turning off AVX2, AVX, FMA3 and FP16. Four times the worst,
    /// rounded up, is 0.01.
    const CORNER_TOLERANCE: f64 = 0.01;

    /// The reference read from the text of a reference file: `reference N`, `crop x y width
    /// height`, then per transform a `transform N` line and its three rows of three numbers.
    fn parse(text: &str) -> Self {
        let mut reference = 0;
        let mut crop = Rectangle {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        let mut transforms = Vec::new();
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let mut words = line.split_whitespace();
            match words.next() {
                Some("reference") => reference = Self::number(words.next()),
                Some("crop") => crop = Self::rectangle(words),
                Some("transform") => transforms.push(Self::transform(&mut lines)),
                other => panic!("unexpected line start {other:?} in the alignment reference"),
            }
        }
        AlignmentReference {
            reference,
            crop,
            transforms,
        }
    }

    /// The unsigned number in `word`.
    fn number<T: std::str::FromStr>(word: Option<&str>) -> T {
        match word.expect("a number is present").parse() {
            Ok(number) => number,
            Err(_) => panic!("{word:?} is not a number"),
        }
    }

    /// The rectangle of the four numbers of a `crop` line.
    fn rectangle<'a>(mut words: impl Iterator<Item = &'a str>) -> Rectangle {
        Rectangle {
            x: Self::number(words.next()),
            y: Self::number(words.next()),
            width: Self::number(words.next()),
            height: Self::number(words.next()),
        }
    }

    /// The transform of the next three lines.
    fn transform<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Transform {
        let mut matrix = [[0.0; 3]; 3];
        for row in &mut matrix {
            let line = lines.next().expect("a transform has three rows");
            let mut words = line.split_whitespace();
            for value in row.iter_mut() {
                *value = Self::number(words.next());
            }
        }
        Transform(matrix)
    }

    /// The largest difference, in pixels, between a crop edge of the reference and of `actual`.
    fn crop_difference(&self, actual: &Rectangle) -> f64 {
        let edges = |crop: &Rectangle| [crop.x, crop.y, crop.x + crop.width, crop.y + crop.height];
        edges(&self.crop)
            .into_iter()
            .zip(edges(actual))
            .map(|(expected, found)| (f64::from(expected) - f64::from(found)).abs())
            .fold(0.0, f64::max)
    }

    /// The largest distance, in pixels, between where `transform` and the reference transform of
    /// frame `index` move a corner of a frame of the synthetic stacks.
    fn corner_difference(&self, index: usize, transform: &Transform) -> f64 {
        let size = SyntheticStack::SMALL_SIZE;
        let (width, height) = (f64::from(size.width), f64::from(size.height));
        [(0.0, 0.0), (width, 0.0), (0.0, height), (width, height)]
            .into_iter()
            .map(|(x, y)| {
                let corner = Point { x, y };
                let expected = self.transforms[index].apply(corner);
                let found = transform.apply(corner);
                (expected.x - found.x).hypot(expected.y - found.y)
            })
            .fold(0.0, f64::max)
    }

    /// The worst corner distance over all the transforms of `actual`.
    fn worst_corner_difference(&self, actual: &Alignment) -> f64 {
        actual
            .transforms
            .iter()
            .enumerate()
            .map(|(index, transform)| self.corner_difference(index, transform))
            .fold(0.0, f64::max)
    }

    /// Fails unless `actual` has the reference frame, a crop edge within
    /// [`Self::CROP_TOLERANCE`] and every transform within [`Self::CORNER_TOLERANCE`] of the
    /// reference.
    fn check_against(&self, actual: &Alignment) {
        assert_eq!(
            actual.reference, self.reference,
            "the reference frame differs"
        );
        assert_eq!(
            actual.transforms.len(),
            self.transforms.len(),
            "the number of transforms differs"
        );
        let crop = self.crop_difference(&actual.crop);
        assert!(
            crop <= Self::CROP_TOLERANCE,
            "a crop edge differs by {crop} pixels; the tolerance is {}",
            Self::CROP_TOLERANCE
        );
        let corner = self.worst_corner_difference(actual);
        assert!(
            corner <= Self::CORNER_TOLERANCE,
            "a frame corner moves {corner} pixels from the reference; the tolerance is {}",
            Self::CORNER_TOLERANCE
        );
    }
}
/// An event sink that drops every event.
struct Silent;

impl EventSink<GroupEvent> for Silent {
    fn send(&self, _event: GroupEvent) {}
}

/// The synthetic stack the fingerprints run on.
struct FingerprintStack;

impl FingerprintStack {
    /// Four frames that drift from one to the next, so the crop is smaller than the frame.
    fn frames() -> SyntheticStack {
        SyntheticStack::drifting(&Drift::standard(SyntheticStack::SMALL_SIZE, 4, 11))
    }

    /// The whole per-group pipeline with `method`, and the written TIFF decoded back.
    fn stacked(method: MethodChoice) -> Rgb16 {
        let folder = TemporaryFolder::create(match method {
            MethodChoice::DepthMap => "fingerprint_depth_map",
            MethodChoice::Pyramid => "fingerprint_pyramid",
        });
        let paths = TemporaryFolder::write_group_files(&Self::frames(), &folder, "synth_", 1_000);
        let job = GroupJob {
            group: GroupId(1),
            name: "Group 1".into(),
            directory: folder.clone(),
            frames: TemporaryFolder::file_sources(&paths),
        };
        let settings = StackSettings {
            method,
            ..StackSettings::default()
        };
        let output = GroupPipeline::process(&job, &settings, &Silent, &CancelToken::new())
            .expect("the group is stacked");
        RasterDecoder::decode(&output).expect("the output decodes")
    }
}

impl FingerprintStack {
    /// The Similarity alignment of the frames.
    fn aligned() -> Alignment {
        let stack = Self::frames();
        let sources: Vec<&dyn FrameSource> = stack
            .frames
            .iter()
            .map(|frame| frame as &dyn FrameSource)
            .collect();
        let quiet = |_: Progress| {};
        StackAligner::align(
            &sources,
            TransformMode::Similarity,
            WorkResolution::Full,
            &quiet,
            &CancelToken::new(),
        )
        .expect("the stack aligns")
    }
}

/// The depth-map pipeline's output is the reference output, within the block tolerance.
#[test]
fn depth_map_output_matches_the_baseline() {
    let _heavy = HeavyTest::begin();
    let reference = BlockMeans::parse(include_str!("../data/fingerprints/depth_map.txt"));
    let actual = BlockMeans::of_image(&FingerprintStack::stacked(MethodChoice::DepthMap));
    reference.check_against(&actual);
}

/// The pyramid pipeline's output is the reference output, within the block tolerance.
#[test]
fn pyramid_output_matches_the_baseline() {
    let _heavy = HeavyTest::begin();
    let reference = BlockMeans::parse(include_str!("../data/fingerprints/pyramid.txt"));
    let actual = BlockMeans::of_image(&FingerprintStack::stacked(MethodChoice::Pyramid));
    reference.check_against(&actual);
}

/// The reference frame, the crop and the transforms of the Similarity alignment are the reference
/// ones, within the crop and corner tolerances.
#[test]
fn alignment_transforms_match_the_baseline() {
    let _heavy = HeavyTest::begin();
    let reference = AlignmentReference::parse(include_str!("../data/fingerprints/alignment.txt"));
    reference.check_against(&FingerprintStack::aligned());
}
