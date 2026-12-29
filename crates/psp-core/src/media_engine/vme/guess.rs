//! The operations for which more than one function agrees with the program.
//! See docs/hardware/vme.md#what-the-uses-tell-about-the-operations

use super::memory::extend;

/// The limit of a word with 24 bits.
const LOWEST: i32 = -0x80_0000;
const ALL_BITS: u32 = 0xFF_FFFF;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Guess {
    Magnitude,
    /// The smaller input.
    Smaller,
    /// The back input, shifted by the front input.
    ShiftRight,
    ShiftLeft,
    And,
    Or,
    Xor,
    Not,
}

impl Guess {
    pub(super) fn from_code(code: u32) -> Option<Self> {
        match code {
            0x0A0 => Some(Self::ShiftLeft),
            0x0A8 => Some(Self::ShiftRight),
            0x0C0 => Some(Self::And),
            0x0D0 => Some(Self::Or),
            0x0E0 => Some(Self::Xor),
            0x0FC => Some(Self::Not),
            0x148 => Some(Self::Smaller),
            0x1C4 => Some(Self::Magnitude),
            _ => None,
        }
    }

    pub(super) fn code(self) -> u32 {
        match self {
            Self::ShiftLeft => 0x0A0,
            Self::ShiftRight => 0x0A8,
            Self::And => 0x0C0,
            Self::Or => 0x0D0,
            Self::Xor => 0x0E0,
            Self::Not => 0x0FC,
            Self::Smaller => 0x148,
            Self::Magnitude => 0x1C4,
        }
    }

    pub(super) fn has_front(self) -> bool {
        match self {
            Self::Magnitude | Self::Not => false,
            Self::Smaller
            | Self::ShiftRight
            | Self::ShiftLeft
            | Self::And
            | Self::Or
            | Self::Xor => true,
        }
    }

    /// Returns nothing if the possible functions do not all give the same result.
    pub(super) fn result(self, front: i32, back: i32) -> Option<i32> {
        let [front_word, back_word] = [front, back].map(word);
        match self {
            Self::Smaller => same(&[word(front.min(back)), front_word.min(back_word), front_word]),
            Self::ShiftRight => shift_right(front, back),
            Self::ShiftLeft => shift_left(front, back),
            Self::And => same(&[front_word & back_word, front_word.min(back_word)]),
            Self::Or => same(&[
                front_word | back_word,
                word(front + back),
                front_word ^ back_word,
                front_word,
                word(front - back),
                front_word.max(back_word),
            ]),
            Self::Xor => same(&[front_word ^ back_word, front_word.abs_diff(back_word)]),
            Self::Not => same(&[word(!back), if back == 0 { ALL_BITS } else { 0 }]),
            Self::Magnitude => (back != LOWEST).then_some(back.abs()),
        }
    }

    /// What we do not know, for the fault.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::Magnitude => "the largest result",
            Self::Smaller | Self::And | Self::Or | Self::Xor | Self::Not => "the function",
            Self::ShiftRight => "the rounding or the sign",
            Self::ShiftLeft => "the rule for large results",
        }
    }
}

fn word(number: i32) -> u32 {
    number.cast_unsigned() & ALL_BITS
}

/// The number, if all words are equal.
fn same(words: &[u32]) -> Option<i32> {
    let (first, others) = words.split_first()?;
    let are_equal = others.iter().all(|other| other == first);
    are_equal.then_some(extend(*first).cast_signed())
}

/// With and without the sign, with and without rounding, and a rotation of 64 bits.
fn shift_right(count: i32, number: i32) -> Option<i32> {
    let count = u32::try_from(count)
        .ok()
        .filter(|count| *count < u64::BITS)?;
    let half = if count == 0 { 0 } else { 1 << (count - 1) };
    let with_sign = i64::from(number);
    let without_sign = i64::from(word(number));
    let low_word = |value: i64| value as u32 & ALL_BITS;
    same(&[
        low_word(with_sign >> count),
        low_word(with_sign.wrapping_add(half) >> count),
        low_word(without_sign >> count),
        low_word(without_sign.wrapping_add(half) >> count),
        low_word(with_sign.rotate_right(count)),
    ])
}

/// Only a result with 24 bits is certain.
fn shift_left(count: i32, number: i32) -> Option<i32> {
    let count = u32::try_from(count)
        .ok()
        .filter(|count| *count < u64::BITS)?;
    if number == 0 {
        return Some(0);
    }
    let factor = 1_i32.checked_shl(count).filter(|factor| *factor > 0)?;
    let result = number.checked_mul(factor)?;
    (LOWEST..=-(LOWEST + 1)).contains(&result).then_some(result)
}
