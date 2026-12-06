//! Reading and writing pixels and files: sources, decoding, thumbnails, metadata, the
//! on-disk frame cache and the output TIFF.

pub mod cache;
pub mod icc;
pub mod metadata;
pub mod output_path;
pub mod raster;
pub mod raw;
pub mod source;
pub mod thumbnail;
pub mod tiff;
