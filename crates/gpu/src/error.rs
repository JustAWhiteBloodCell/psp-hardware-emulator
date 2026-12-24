use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A side is 0 or larger than `LARGEST_SIDE`.
    Size {
        width: u32,
        height: u32,
    },
    Sdl(sdl3::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { width, height } => {
                write!(f, "an image cannot have {width} x {height} pixels")
            }
            Self::Sdl(error) => write!(f, "SDL: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<sdl3::Error> for Error {
    fn from(error: sdl3::Error) -> Self {
        Self::Sdl(error)
    }
}
