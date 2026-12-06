//! What the Method step edits: transform mode, fusion method and the
//! parameters of each method (A2, A3, A17). The defaults and ranges here are
//! the single source of the numbers in design.md's parameter table.

use crate::align::model::TransformMode;
pub use crate::fusion::pyramid_maximum::PyramidParameters;
use crate::{Error, Result};
use std::ops::RangeInclusive;

/// Which fusion method runs for the batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MethodChoice {
    #[default]
    DepthMap,
    Pyramid,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthMapParameters {
    /// Smoothing radius of the depth map in pixels at full resolution.
    pub smoothing_radius: u32,
    /// Transition width between neighbouring frames, in frames.
    pub transition_width: f32,
}

impl DepthMapParameters {
    pub const RADIUS_RANGE: RangeInclusive<u32> = 2..=64;
    pub const TRANSITION_RANGE: RangeInclusive<f32> = 1.0..=4.0;

    pub fn validate(&self) -> Result<()> {
        if !Self::RADIUS_RANGE.contains(&self.smoothing_radius) {
            return Err(Error::Invalid(format!(
                "Smoothing radius must be between 2 and 64 px, got {}",
                self.smoothing_radius
            )));
        }
        if !Self::TRANSITION_RANGE.contains(&self.transition_width) {
            return Err(Error::Invalid(format!(
                "Transition width must be between 1.0 and 4.0 frames, got {}",
                self.transition_width
            )));
        }
        Ok(())
    }
}

impl Default for DepthMapParameters {
    fn default() -> Self {
        Self {
            smoothing_radius: 16,
            transition_width: 1.0,
        }
    }
}

/// Which skip links (k, k + 2) full-resolution alignment computes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkipLinks {
    /// Every one: they average chain drift but double the work.
    Always,
    /// Only where a neighbour link touching frame k failed: bridges.
    #[default]
    OnFailure,
}

/// Tuning of the alignment search (A16). Every number the alignment reads
/// lives here; the defaults are the values measured on real stacks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlignParameters {
    /// ECC iterations per coarse pyramid level (every level but full resolution).
    pub coarse_iterations: u32,
    /// ECC iterations at full resolution, the last pyramid level.
    pub full_resolution_iterations: u32,
    /// Most rounds of the similarity/scale projection per coarse pyramid level.
    pub projection_rounds: u32,
    /// Most rounds of the projection at full resolution, where one ECC run is costly.
    pub full_resolution_rounds: u32,
    /// The projection rounds stop once no frame corner moves more than this many pixels.
    pub convergence_pixels: f64,
    /// Smallest long side the coarsest pyramid level may have, in pixels.
    pub coarsest_side: u32,
    /// Most pyramid levels, full resolution included.
    pub maximum_levels: u32,
    /// Links aligned at the same time; 1 aligns them one after the other.
    pub parallel_links: u32,
    /// Which skip links full-resolution alignment computes; the half-size
    /// analysis alignment always computes all of them.
    pub skip_links: SkipLinks,
    /// Pyramid level (0 = full resolution) down to which skip links (k, k + 2)
    /// refine; neighbour links always refine at full resolution.
    pub skip_link_minimum_level: u32,
    /// Sparse direct refinement replaces OpenCV ECC at the pyramid levels up to
    /// this index (0 = full resolution) whose long side exceeds 1000 px; coarser
    /// levels keep OpenCV ECC. `None` keeps OpenCV ECC everywhere.
    pub sparse_from_level: Option<u32>,
    /// The sparse samples are chosen per cell of a `sparse_grid` x `sparse_grid`
    /// grid over the reference plane, so they cover the whole frame.
    pub sparse_grid: u32,
    /// Share of the pixels of each grid cell kept as samples, the ones with the
    /// largest gradient.
    pub sparse_fraction: f64,
}

impl AlignParameters {
    pub const ITERATIONS_RANGE: RangeInclusive<u32> = 1..=200;
    pub const ROUNDS_RANGE: RangeInclusive<u32> = 1..=10;
    pub const CONVERGENCE_RANGE: RangeInclusive<f64> = 0.001..=1.0;
    pub const COARSEST_SIDE_RANGE: RangeInclusive<u32> = 100..=1000;
    pub const LEVELS_RANGE: RangeInclusive<u32> = 1..=6;
    pub const PARALLEL_RANGE: RangeInclusive<u32> = 1..=8;
    pub const SKIP_LEVEL_RANGE: RangeInclusive<u32> = 0..=3;
    pub const SPARSE_LEVEL_RANGE: RangeInclusive<u32> = 0..=5;
    pub const SPARSE_GRID_RANGE: RangeInclusive<u32> = 2..=64;
    pub const SPARSE_FRACTION_RANGE: RangeInclusive<f64> = 0.005..=0.5;

    /// Checks that `value` lies in `range`; the message names the setting `name`.
    fn check<T: PartialOrd + std::fmt::Display + Copy>(
        name: &str,
        value: T,
        range: &RangeInclusive<T>,
    ) -> Result<()> {
        if range.contains(&value) {
            return Ok(());
        }
        Err(Error::Invalid(format!(
            "Alignment setting {name} must be between {} and {}, got {v}",
            range.start(),
            range.end(),
            v = value
        )))
    }

    /// Checks every value against its range; the message names the field.
    pub fn validate(&self) -> Result<()> {
        Self::check(
            "coarse_iterations",
            self.coarse_iterations,
            &Self::ITERATIONS_RANGE,
        )?;
        Self::check(
            "full_res_iterations",
            self.full_resolution_iterations,
            &Self::ITERATIONS_RANGE,
        )?;
        Self::check(
            "projection_rounds",
            self.projection_rounds,
            &Self::ROUNDS_RANGE,
        )?;
        Self::check(
            "convergence_px",
            self.convergence_pixels,
            &Self::CONVERGENCE_RANGE,
        )?;
        Self::check(
            "coarsest_side",
            self.coarsest_side,
            &Self::COARSEST_SIDE_RANGE,
        )?;
        Self::check("max_levels", self.maximum_levels, &Self::LEVELS_RANGE)?;
        Self::check("parallel_links", self.parallel_links, &Self::PARALLEL_RANGE)?;
        Self::check(
            "skip_link_min_level",
            self.skip_link_minimum_level,
            &Self::SKIP_LEVEL_RANGE,
        )?;
        if let Some(level) = self.sparse_from_level {
            Self::check("sparse_from_level", level, &Self::SPARSE_LEVEL_RANGE)?;
        }
        Self::check("sparse_grid", self.sparse_grid, &Self::SPARSE_GRID_RANGE)?;
        Self::check(
            "sparse_fraction",
            self.sparse_fraction,
            &Self::SPARSE_FRACTION_RANGE,
        )
    }
}

impl Default for AlignParameters {
    fn default() -> Self {
        Self {
            coarse_iterations: 15,
            full_resolution_iterations: 8,
            projection_rounds: 1,
            full_resolution_rounds: 1,
            convergence_pixels: 0.05,
            coarsest_side: 400,
            maximum_levels: 4,
            // Planes are views of the frame cache and samples are small: four
            // links at a time stay far below the 5 GB bound.
            parallel_links: 4,
            skip_links: SkipLinks::OnFailure,
            skip_link_minimum_level: 0,
            sparse_from_level: Some(2),
            sparse_grid: 16,
            sparse_fraction: 0.05,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackSettings {
    pub transform: TransformMode,
    pub method: MethodChoice,
    pub depth_map: DepthMapParameters,
    pub pyramid: PyramidParameters,
    pub align: AlignParameters,
}

impl Default for StackSettings {
    fn default() -> Self {
        Self {
            transform: TransformMode::Auto,
            method: MethodChoice::DepthMap,
            depth_map: DepthMapParameters::default(),
            pyramid: PyramidParameters::default(),
            align: AlignParameters::default(),
        }
    }
}

impl StackSettings {
    /// Puts both methods' parameters back to their defaults; the transform
    /// mode and the method choice stay.
    pub fn reset_method_parameters(&mut self) {
        self.depth_map = DepthMapParameters::default();
        self.pyramid = PyramidParameters::default();
    }

    /// Checks the parameters of every method against their ranges.
    pub fn validate(&self) -> Result<()> {
        self.depth_map.validate()?;
        self.pyramid.validate()?;
        self.align.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_auto_depth_map_with_a17_defaults() {
        let settings = StackSettings::default();
        assert_eq!(settings.transform, TransformMode::Auto);
        assert_eq!(settings.method, MethodChoice::DepthMap);
        assert_eq!(settings.depth_map.smoothing_radius, 16);
        assert_eq!(settings.depth_map.transition_width, 1.0);
        assert_eq!(settings.pyramid.levels, 6);
        assert_eq!(settings.pyramid.activity_window, 3);
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn reset_restores_method_defaults_only() {
        let mut settings = StackSettings {
            transform: TransformMode::Perspective,
            method: MethodChoice::Pyramid,
            depth_map: DepthMapParameters {
                smoothing_radius: 40,
                transition_width: 2.5,
            },
            pyramid: PyramidParameters {
                levels: 4,
                activity_window: 7,
            },
            align: AlignParameters::default(),
        };
        settings.reset_method_parameters();
        assert_eq!(settings.depth_map, DepthMapParameters::default());
        assert_eq!(settings.pyramid, PyramidParameters::default());
        assert_eq!(settings.transform, TransformMode::Perspective);
        assert_eq!(settings.method, MethodChoice::Pyramid);
    }

    #[test]
    fn out_of_range_parameters_are_rejected() {
        let ok = StackSettings::default();
        let mut cases = Vec::new();
        for radius in [1, 65] {
            let mut settings = ok;
            settings.depth_map.smoothing_radius = radius;
            cases.push(settings);
        }
        for width in [0.9, 4.1, f32::NAN] {
            let mut settings = ok;
            settings.depth_map.transition_width = width;
            cases.push(settings);
        }
        for levels in [2, 9] {
            let mut settings = ok;
            settings.pyramid.levels = levels;
            cases.push(settings);
        }
        for window in [1, 4, 9] {
            let mut settings = ok;
            settings.pyramid.activity_window = window;
            cases.push(settings);
        }
        for settings in cases {
            assert!(
                settings.validate().is_err(),
                "{s:?} must be rejected",
                s = settings
            );
        }
        // The range ends themselves are valid.
        let mut edge = ok;
        edge.depth_map = DepthMapParameters {
            smoothing_radius: 64,
            transition_width: 4.0,
        };
        edge.pyramid = PyramidParameters {
            levels: 8,
            activity_window: 7,
        };
        assert!(edge.validate().is_ok());
        edge.depth_map.smoothing_radius = 2;
        edge.depth_map.transition_width = 1.0;
        edge.pyramid.levels = 3;
        assert!(edge.validate().is_ok());
    }

    /// What the alignment settings tests read: this file's own source and the invalid cases.
    struct AlignSource;

    impl AlignSource {
        /// Reads this file's own source and counts the `pub` fields of `AlignParameters`,
        /// failing when one lacks a doc comment.
        fn documented_align_fields() -> usize {
            let source = include_str!("settings.rs");
            let body = source
                .split("pub struct AlignParameters {")
                .nth(1)
                .and_then(|text| text.split("\n}\n").next())
                .unwrap();
            let fields: Vec<&str> = body.lines().map(str::trim).collect();
            let mut count = 0;
            for (index, line) in fields.iter().enumerate() {
                if line.starts_with("pub ") {
                    count += 1;
                    assert!(
                        (0..index)
                            .rev()
                            .take_while(|&earlier| fields[earlier].starts_with("///"))
                            .count()
                            > 0,
                        "{l} lacks a doc comment",
                        l = line
                    );
                }
            }
            count
        }

        /// Parameters that are each out of range in one field, with that field's name.
        fn out_of_range(ok: AlignParameters) -> Vec<(&'static str, AlignParameters)> {
            type Edit = fn(&mut AlignParameters);
            let edits: [(&'static str, Edit); 13] = [
                ("coarse_iterations", |align| align.coarse_iterations = 0),
                ("full_res_iterations", |align| {
                    align.full_resolution_iterations = 201
                }),
                ("projection_rounds", |align| align.projection_rounds = 0),
                ("convergence_px", |align| align.convergence_pixels = 0.0),
                ("convergence_px", |align| {
                    align.convergence_pixels = f64::NAN
                }),
                ("coarsest_side", |align| align.coarsest_side = 50),
                ("max_levels", |align| align.maximum_levels = 7),
                ("parallel_links", |align| align.parallel_links = 0),
                ("skip_link_min_level", |align| {
                    align.skip_link_minimum_level = 4
                }),
                ("sparse_from_level", |align| {
                    align.sparse_from_level = Some(6)
                }),
                ("sparse_grid", |align| align.sparse_grid = 1),
                ("sparse_fraction", |align| align.sparse_fraction = 0.0),
                ("sparse_fraction", |align| align.sparse_fraction = f64::NAN),
            ];
            edits
                .into_iter()
                .map(|(name, edit)| {
                    let mut changed = ok;
                    edit(&mut changed);
                    (name, changed)
                })
                .collect()
        }
    }

    /// Align parameters live in stack settings with documented defaults.
    #[test]
    fn align_parameters_live_in_stack_settings_with_documented_defaults() {
        assert_eq!(StackSettings::default().align, AlignParameters::default());
        // Every field carries a doc comment.
        assert_eq!(AlignSource::documented_align_fields(), 13);
        let ok = AlignParameters::default();
        assert_eq!(
            (ok.sparse_from_level, ok.sparse_grid, ok.sparse_fraction),
            (Some(2), 16, 0.05)
        );
        assert_eq!(ok.parallel_links, 4);
        assert!(ok.validate().is_ok());
        let cases = AlignSource::out_of_range(ok);
        for (name, parameters) in cases {
            let message = parameters.validate().unwrap_err().to_string();
            assert!(message.contains(name), "{name}: {msg}", msg = message);
            let settings = StackSettings {
                align: parameters,
                ..StackSettings::default()
            };
            assert!(settings.validate().is_err());
        }
    }
}
