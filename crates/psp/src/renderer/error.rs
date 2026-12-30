use psp_core::fault::Fault;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Memory(Fault),
    Gpu(gpu::Error),
    /// The two parts of the renderer do not agree.
    NoImage,
    /// The thread of the GPU had an error, or it ended.
    NoAnswer,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory(fault) => fault.fmt(f),
            Self::Gpu(error) => error.fmt(f),
            Self::NoImage => write!(f, "the renderer does not have this image"),
            Self::NoAnswer => write!(f, "the thread of the GPU could not do an earlier draw"),
        }
    }
}

impl std::error::Error for Error {}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        Self::Memory(fault)
    }
}

impl From<sdl3::Error> for Error {
    fn from(error: sdl3::Error) -> Self {
        Self::Gpu(error.into())
    }
}

impl From<gpu::Error> for Error {
    fn from(error: gpu::Error) -> Self {
        Self::Gpu(error)
    }
}

/// A fault cannot contain the text of SDL, so this shows it on the terminal.
pub fn report(error: &Error) -> Fault {
    match error {
        Error::Memory(fault) => *fault,
        Error::Gpu(_) | Error::NoImage | Error::NoAnswer => {
            eprintln!("{error}");
            Fault::Renderer
        }
    }
}
