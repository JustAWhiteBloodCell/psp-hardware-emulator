//! The operations for which more than one function agrees with the program.
//! See docs/hardware/vme.md#what-the-uses-tell-about-the-operations

/// The limit of a word with 24 bits.
const LOWEST: i32 = -0x80_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Guess {
    Magnitude,
}

impl Guess {
    pub(super) fn from_code(code: u32) -> Option<Self> {
        match code {
            0x1C4 => Some(Self::Magnitude),
            _ => None,
        }
    }

    pub(super) fn code(self) -> u32 {
        match self {
            Self::Magnitude => 0x1C4,
        }
    }

    pub(super) fn has_front(self) -> bool {
        match self {
            Self::Magnitude => false,
        }
    }

    /// Returns nothing if the possible functions do not all give the same result.
    pub(super) fn result(self, _front: i32, back: i32) -> Option<i32> {
        match self {
            Self::Magnitude => (back != LOWEST).then_some(back.abs()),
        }
    }

    /// What we do not know, for the fault.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Magnitude => "the largest result",
        }
    }
}
