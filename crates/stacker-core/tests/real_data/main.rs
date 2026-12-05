//! The real-data tests that read no process-wide counter: decoding, grouping and outliers on
//! the user's real CR3 files. They run only with the `real-data` feature and fail, never skip,
//! when the files are missing.

mod decode;
mod grouping;
mod outliers;
