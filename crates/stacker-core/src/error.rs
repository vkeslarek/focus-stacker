//! The error type of every worker operation of the crate, and its `Result` alias.

use std::fmt;

/// The error of every worker operation in this crate.
#[derive(Debug)]
pub enum Error {
    /// A file system or other I/O failure.
    Io(std::io::Error),
    /// LibRaw failed; the message is LibRaw's own.
    Raw(String),
    /// libvips failed; the message is libvips' own.
    Vips(String),
    /// OpenCV failed; the message is OpenCV's own.
    OpenCv(String),
    /// The operation stopped because its `CancelToken` was cancelled.
    Cancelled,
    /// The input is not usable, for example an unsupported file type; the message says why.
    Invalid(String),
}

/// The result type of this crate, with `Error` as the error.
pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(error) => write!(formatter, "I/O error: {e}", e = error),
            Error::Raw(message) => write!(formatter, "RAW error: {m}", m = message),
            Error::Vips(message) => write!(formatter, "libvips error: {m}", m = message),
            Error::OpenCv(message) => write!(formatter, "OpenCV error: {m}", m = message),
            Error::Cancelled => write!(formatter, "cancelled"),
            Error::Invalid(message) => write!(formatter, "invalid input: {m}", m = message),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Io(error)
    }
}

impl From<opencv::Error> for Error {
    fn from(error: opencv::Error) -> Self {
        Error::OpenCv(error.message)
    }
}
