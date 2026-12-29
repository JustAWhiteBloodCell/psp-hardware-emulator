//! The operations for which more than one function agrees with the program.
//! See docs/hardware/vme.md#what-the-uses-tell-about-the-operations

use super::memory::extend;

/// The limit of a word with 24 bits.
const LOWEST: i32 = -0x80_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Guess {
    Magnitude,
    /// The smaller input.
    Smaller,
}

impl Guess {
    pub(super) fn from_code(code: u32) -> Option<Self> {
        match code {
            0x148 => Some(Self::Smaller),
            0x1C4 => Some(Self::Magnitude),
            _ => None,
        }
    }

    pub(super) fn code(self) -> u32 {
        match self {
            Self::Smaller => 0x148,
            Self::Magnitude => 0x1C4,
        }
    }

    pub(super) fn has_front(self) -> bool {
        match self {
            Self::Magnitude => false,
            Self::Smaller => true,
        }
    }

    /// Returns nothing if the possible functions do not all give the same result.
    pub(super) fn result(self, front: i32, back: i32) -> Option<i32> {
        let [front_word, back_word] = [front, back].map(word);
        match self {
            Self::Smaller => same(&[word(front.min(back)), front_word.min(back_word), front_word]),
            Self::Magnitude => (back != LOWEST).then_some(back.abs()),
        }
    }

    /// What we do not know, for the fault.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Magnitude => "the largest result",
            Self::Smaller => "the function",
        }
    }
}

fn word(number: i32) -> u32 {
    number.cast_unsigned() & 0xFF_FFFF
}

/// The number, if all words are equal.
fn same(words: &[u32]) -> Option<i32> {
    let (first, others) = words.split_first()?;
    let are_equal = others.iter().all(|other| other == first);
    are_equal.then_some(extend(*first).cast_signed())
}
