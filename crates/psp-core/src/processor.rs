use std::fmt;

/// The PSP has two CPUs of the same type. See docs/hardware/media-engine.md
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    Main,
    MediaEngine,
}

impl Processor {
    /// The value of coprocessor 0 register 22.
    pub(crate) fn id(self) -> u32 {
        match self {
            Self::Main => 0,
            Self::MediaEngine => 1,
        }
    }

    pub(crate) fn has_vfpu(self) -> bool {
        match self {
            Self::Main => true,
            Self::MediaEngine => false,
        }
    }
}

impl fmt::Display for Processor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Main => "CPU",
            Self::MediaEngine => "Media Engine",
        })
    }
}
