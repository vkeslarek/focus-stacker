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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "I/O error: {e}"),
            Error::Raw(m) => write!(f, "RAW error: {m}"),
            Error::Vips(m) => write!(f, "libvips error: {m}"),
            Error::OpenCv(m) => write!(f, "OpenCV error: {m}"),
            Error::Cancelled => write!(f, "cancelled"),
            Error::Invalid(m) => write!(f, "invalid input: {m}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<opencv::Error> for Error {
    fn from(e: opencv::Error) -> Self {
        Error::OpenCv(e.message)
    }
}
