//! Deterministic fixtures for tests (feature `testkit`).

pub mod fabricate;
pub mod files;
pub mod heavy;
pub mod scene;
pub mod synth;
pub mod tiffcheck;

/// How a test opens the frame files of a path; see `api::Stacker::set_frame_source`.
pub type FrameSourceFactory = std::sync::Arc<
    dyn Fn(&std::path::Path) -> std::sync::Arc<dyn crate::io::source::FrameSource> + Send + Sync,
>;
