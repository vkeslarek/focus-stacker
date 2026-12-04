//! Per-file metadata record.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Raw,
    Raster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeSource {
    Exif,
    FileModified,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameMeta {
    pub kind: FileKind,
    /// Seconds since the epoch.
    pub capture_time: i64,
    pub time_source: TimeSource,
    pub camera: String,
    pub lens: String,
    pub focal_length_mm: f32,
    /// Oriented pixel size of the decoded image (camera rotation applied).
    pub width: u32,
    pub height: u32,
}
