use std::fmt;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Raw(String),
    Vips(String),
    /// OpenCV failed; the message is OpenCV's own.
    OpenCv(String),
    Cancelled,
    Invalid(String),
}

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
