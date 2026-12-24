use psp_core::fault::Fault;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Memory(Fault),
    Gpu(gpu::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory(fault) => fault.fmt(f),
            Self::Gpu(error) => error.fmt(f),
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

/// A fault has no text from SDL, so the program shows it here.
impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        match error {
            Error::Memory(fault) => fault,
            Error::Gpu(error) => {
                eprintln!("{error}");
                Self::Renderer
            }
        }
    }
}

impl From<gpu::Error> for Error {
    fn from(error: gpu::Error) -> Self {
        Self::Gpu(error)
    }
}
