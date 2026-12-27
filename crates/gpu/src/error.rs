use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A side is 0 or larger than `LARGEST_SIDE`.
    Size {
        width: u32,
        height: u32,
    },
    /// The number of bytes does not agree with the size of the image.
    Length(usize),
    /// Each picture in the window must wait for the display.
    OnlyWaits,
    Sdl(sdl3::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { width, height } => {
                write!(f, "an image cannot have {width} x {height} pixels")
            }
            Self::Length(length) => write!(f, "{length} bytes do not fill the image"),
            Self::OnlyWaits => write!(
                f,
                "the GPU can show pictures only at the speed of the display"
            ),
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
