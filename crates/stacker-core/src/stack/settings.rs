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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackSettings {
    pub transform: TransformMode,
    pub method: MethodChoice,
    pub depth_map: DepthMapParams,
    pub pyramid: PyramidParams,
}

impl Default for StackSettings {
    fn default() -> Self {
        Self {
            transform: TransformMode::Auto,
            method: MethodChoice::DepthMap,
            depth_map: DepthMapParams::default(),
            pyramid: PyramidParams::default(),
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
        self.pyramid.validate()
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
}
