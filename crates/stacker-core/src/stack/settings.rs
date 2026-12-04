//! What the Method step edits: transform mode, fusion method and the
//! parameters of each method (A2, A3, A17). The defaults and ranges here are
//! the single source of the numbers in design.md's parameter table.

use crate::align::model::TransformMode;
pub use crate::fusion::pmax::PyramidParams;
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
pub struct DepthMapParams {
    /// Smoothing radius of the depth map in pixels at full resolution.
    pub smoothing_radius: u32,
    /// Transition width between neighbouring frames, in frames.
    pub transition_width: f32,
}

impl DepthMapParams {
    pub const RADIUS_RANGE: RangeInclusive<u32> = 2..=64;
    pub const TRANSITION_RANGE: RangeInclusive<f32> = 1.0..=4.0;

    pub fn validate(&self) -> Result<()> {
        if !Self::RADIUS_RANGE.contains(&self.smoothing_radius) {
            return Err(invalid(format!(
                "Smoothing radius must be between 2 and 64 px, got {}",
                self.smoothing_radius
            )));
        }
        if !Self::TRANSITION_RANGE.contains(&self.transition_width) {
            return Err(invalid(format!(
                "Transition width must be between 1.0 and 4.0 frames, got {}",
                self.transition_width
            )));
        }
        Ok(())
    }
}

impl Default for DepthMapParams {
    fn default() -> Self {
        Self {
            smoothing_radius: 16,
            transition_width: 1.0,
        }
    }
}

impl PyramidParams {
    pub const LEVELS_RANGE: RangeInclusive<u32> = 3..=8;
    pub const ACTIVITY_WINDOWS: [u32; 3] = [3, 5, 7];

    pub fn validate(&self) -> Result<()> {
        if !Self::LEVELS_RANGE.contains(&self.levels) {
            return Err(invalid(format!(
                "Pyramid levels must be between 3 and 8, got {}",
                self.levels
            )));
        }
        if !Self::ACTIVITY_WINDOWS.contains(&self.activity_window) {
            return Err(invalid(format!(
                "Activity window must be 3, 5 or 7 px, got {}",
                self.activity_window
            )));
        }
        Ok(())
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
pub struct AlignParams {
    /// ECC iterations per coarse pyramid level (every level but full resolution).
    pub coarse_iterations: u32,
    /// ECC iterations at full resolution, the last pyramid level.
    pub full_res_iterations: u32,
    /// Most rounds of the similarity/scale projection per coarse pyramid level.
    pub projection_rounds: u32,
    /// Most rounds of the projection at full resolution, where one ECC run is costly.
    pub full_res_rounds: u32,
    /// The projection rounds stop once no frame corner moves more than this many pixels.
    pub convergence_px: f64,
    /// Smallest long side the coarsest pyramid level may have, in pixels.
    pub coarsest_side: u32,
    /// Most pyramid levels, full resolution included.
    pub max_levels: u32,
    /// Links aligned at the same time; 1 aligns them one after the other.
    pub parallel_links: u32,
    /// Which skip links full-resolution alignment computes; the half-size
    /// analysis alignment always computes all of them.
    pub skip_links: SkipLinks,
    /// Pyramid level (0 = full resolution) down to which skip links (k, k + 2)
    /// refine; neighbour links always refine at full resolution.
    pub skip_link_min_level: u32,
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

impl AlignParams {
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

    /// Checks every value against its range; the message names the field.
    pub fn validate(&self) -> Result<()> {
        fn check<T: PartialOrd + std::fmt::Display + Copy>(
            name: &str,
            v: T,
            r: &RangeInclusive<T>,
        ) -> Result<()> {
            if r.contains(&v) {
                return Ok(());
            }
            Err(invalid(format!(
                "Alignment setting {name} must be between {} and {}, got {v}",
                r.start(),
                r.end()
            )))
        }
        check(
            "coarse_iterations",
            self.coarse_iterations,
            &Self::ITERATIONS_RANGE,
        )?;
        check(
            "full_res_iterations",
            self.full_res_iterations,
            &Self::ITERATIONS_RANGE,
        )?;
        check(
            "projection_rounds",
            self.projection_rounds,
            &Self::ROUNDS_RANGE,
        )?;
        check(
            "convergence_px",
            self.convergence_px,
            &Self::CONVERGENCE_RANGE,
        )?;
        check(
            "coarsest_side",
            self.coarsest_side,
            &Self::COARSEST_SIDE_RANGE,
        )?;
        check("max_levels", self.max_levels, &Self::LEVELS_RANGE)?;
        check("parallel_links", self.parallel_links, &Self::PARALLEL_RANGE)?;
        check(
            "skip_link_min_level",
            self.skip_link_min_level,
            &Self::SKIP_LEVEL_RANGE,
        )?;
        if let Some(level) = self.sparse_from_level {
            check("sparse_from_level", level, &Self::SPARSE_LEVEL_RANGE)?;
        }
        check("sparse_grid", self.sparse_grid, &Self::SPARSE_GRID_RANGE)?;
        check(
            "sparse_fraction",
            self.sparse_fraction,
            &Self::SPARSE_FRACTION_RANGE,
        )
    }
}

impl Default for AlignParams {
    fn default() -> Self {
        Self {
            coarse_iterations: 15,
            full_res_iterations: 8,
            projection_rounds: 1,
            full_res_rounds: 1,
            convergence_px: 0.05,
            coarsest_side: 400,
            max_levels: 4,
            // Planes are views of the frame cache and samples are small: four
            // links at a time stay far below the 5 GB bound.
            parallel_links: 4,
            skip_links: SkipLinks::OnFailure,
            skip_link_min_level: 0,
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
    pub depth_map: DepthMapParams,
    pub pyramid: PyramidParams,
    pub align: AlignParams,
}

impl Default for StackSettings {
    fn default() -> Self {
        Self {
            transform: TransformMode::Auto,
            method: MethodChoice::DepthMap,
            depth_map: DepthMapParams::default(),
            pyramid: PyramidParams::default(),
            align: AlignParams::default(),
        }
    }
}

impl StackSettings {
    /// Puts both methods' parameters back to their defaults; the transform
    /// mode and the method choice stay.
    pub fn reset_method_params(&mut self) {
        self.depth_map = DepthMapParams::default();
        self.pyramid = PyramidParams::default();
    }

    /// Checks the parameters of every method against their ranges.
    pub fn validate(&self) -> Result<()> {
        self.depth_map.validate()?;
        self.pyramid.validate()?;
        self.align.validate()
    }
}

fn invalid(msg: String) -> Error {
    Error::Invalid(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_auto_depth_map_with_a17_defaults() {
        let s = StackSettings::default();
        assert_eq!(s.transform, TransformMode::Auto);
        assert_eq!(s.method, MethodChoice::DepthMap);
        assert_eq!(s.depth_map.smoothing_radius, 16);
        assert_eq!(s.depth_map.transition_width, 1.0);
        assert_eq!(s.pyramid.levels, 6);
        assert_eq!(s.pyramid.activity_window, 3);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn reset_restores_method_defaults_only() {
        let mut s = StackSettings {
            transform: TransformMode::Perspective,
            method: MethodChoice::Pyramid,
            depth_map: DepthMapParams {
                smoothing_radius: 40,
                transition_width: 2.5,
            },
            pyramid: PyramidParams {
                levels: 4,
                activity_window: 7,
            },
            align: AlignParams::default(),
        };
        s.reset_method_params();
        assert_eq!(s.depth_map, DepthMapParams::default());
        assert_eq!(s.pyramid, PyramidParams::default());
        assert_eq!(s.transform, TransformMode::Perspective);
        assert_eq!(s.method, MethodChoice::Pyramid);
    }

    #[test]
    fn out_of_range_parameters_are_rejected() {
        let ok = StackSettings::default();
        let mut cases = Vec::new();
        for r in [1, 65] {
            let mut s = ok;
            s.depth_map.smoothing_radius = r;
            cases.push(s);
        }
        for w in [0.9, 4.1, f32::NAN] {
            let mut s = ok;
            s.depth_map.transition_width = w;
            cases.push(s);
        }
        for l in [2, 9] {
            let mut s = ok;
            s.pyramid.levels = l;
            cases.push(s);
        }
        for a in [1, 4, 9] {
            let mut s = ok;
            s.pyramid.activity_window = a;
            cases.push(s);
        }
        for s in cases {
            assert!(s.validate().is_err(), "{s:?} must be rejected");
        }
        // The range ends themselves are valid.
        let mut edge = ok;
        edge.depth_map = DepthMapParams {
            smoothing_radius: 64,
            transition_width: 4.0,
        };
        edge.pyramid = PyramidParams {
            levels: 8,
            activity_window: 7,
        };
        assert!(edge.validate().is_ok());
        edge.depth_map.smoothing_radius = 2;
        edge.depth_map.transition_width = 1.0;
        edge.pyramid.levels = 3;
        assert!(edge.validate().is_ok());
    }

    #[test]
    fn align_params_live_in_stack_settings_with_documented_defaults() {
        assert_eq!(StackSettings::default().align, AlignParams::default());
        // Every field carries a doc comment.
        let src = include_str!("settings.rs");
        let body = src
            .split("pub struct AlignParams {")
            .nth(1)
            .and_then(|s| s.split("\n}\n").next())
            .unwrap();
        let fields: Vec<&str> = body.lines().map(str::trim).collect();
        let mut count = 0;
        for (i, l) in fields.iter().enumerate() {
            if l.starts_with("pub ") {
                count += 1;
                assert!(
                    (0..i)
                        .rev()
                        .take_while(|&j| fields[j].starts_with("///"))
                        .count()
                        > 0,
                    "{l} lacks a doc comment"
                );
            }
        }
        assert_eq!(count, 13);
        let ok = AlignParams::default();
        assert_eq!(
            (ok.sparse_from_level, ok.sparse_grid, ok.sparse_fraction),
            (Some(2), 16, 0.05)
        );
        assert_eq!(ok.parallel_links, 4);
        assert!(ok.validate().is_ok());
        let cases: Vec<(&str, AlignParams)> = vec![
            (
                "coarse_iterations",
                AlignParams {
                    coarse_iterations: 0,
                    ..ok
                },
            ),
            (
                "full_res_iterations",
                AlignParams {
                    full_res_iterations: 201,
                    ..ok
                },
            ),
            (
                "projection_rounds",
                AlignParams {
                    projection_rounds: 0,
                    ..ok
                },
            ),
            (
                "convergence_px",
                AlignParams {
                    convergence_px: 0.0,
                    ..ok
                },
            ),
            (
                "convergence_px",
                AlignParams {
                    convergence_px: f64::NAN,
                    ..ok
                },
            ),
            (
                "coarsest_side",
                AlignParams {
                    coarsest_side: 50,
                    ..ok
                },
            ),
            (
                "max_levels",
                AlignParams {
                    max_levels: 7,
                    ..ok
                },
            ),
            (
                "parallel_links",
                AlignParams {
                    parallel_links: 0,
                    ..ok
                },
            ),
            (
                "skip_link_min_level",
                AlignParams {
                    skip_link_min_level: 4,
                    ..ok
                },
            ),
            (
                "sparse_from_level",
                AlignParams {
                    sparse_from_level: Some(6),
                    ..ok
                },
            ),
            (
                "sparse_grid",
                AlignParams {
                    sparse_grid: 1,
                    ..ok
                },
            ),
            (
                "sparse_fraction",
                AlignParams {
                    sparse_fraction: 0.0,
                    ..ok
                },
            ),
            (
                "sparse_fraction",
                AlignParams {
                    sparse_fraction: f64::NAN,
                    ..ok
                },
            ),
        ];
        for (name, p) in cases {
            let msg = p.validate().unwrap_err().to_string();
            assert!(msg.contains(name), "{name}: {msg}");
            let s = StackSettings {
                align: p,
                ..StackSettings::default()
            };
            assert!(s.validate().is_err());
        }
    }
}
