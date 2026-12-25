//! The sequence of addresses for one input or output. See docs/hardware/vme.md#address-generators

use super::fields::Word;
use crate::fault::Fault;

pub(super) const WORDS: usize = 6;
/// The words of a generator that has no work.
const NO_WORK: [u32; WORDS] = [0, 0, 0x8000, 0xC000, 0x0002_0000, 0x0003_0000];
const LEVELS: usize = 3;
const REVERSED: u32 = 0x2003_0006;
const REVERSED_BITS: u32 = 6;

/// One loop. Level 0 is the innermost one.
#[derive(Clone, Copy)]
struct Level {
    count: u32,
    /// What each turn adds to the address.
    step: u32,
}

/// The order of the addresses in the inner loop.
#[derive(Clone, Copy)]
enum Order {
    Forward,
    Backward,
    /// The index has its bits in the reversed order.
    ReversedBits,
}

#[derive(Clone, Copy)]
pub(super) struct Generator {
    start: u32,
    levels: [Level; LEVELS],
    /// The accumulator starts again after each innermost loop.
    pub(super) restarts: bool,
    order: Order,
}

impl Generator {
    /// Returns nothing for a generator that has no work.
    pub(super) fn new(words: [Word; WORDS], data: u32) -> Result<Option<Self>, Fault> {
        let [mode, inner, middle, outer, format, place] = words;
        if words.map(|word| word.value) == NO_WORK {
            return Ok(None);
        }
        // Bit 31 is the permission, and bits 24 to 26 permit the steps.
        mode.require(0xF8F0_F800, 0x8000_0000)?;
        mode.check(mode.bits(16, 4) == data, "the data of a generator")?;
        format.require(0xEBFF_F800, 0x0002_0000)?;
        let order = Order::new(format, place)?;
        let offset = format.bits(0, 11);
        let levels_with_offset = place.bits(19, 3).count_ones();
        let is_known = levels_with_offset == 1 || levels_with_offset == 0 && offset == 0;
        place.check(is_known, "the level of an offset")?;
        Ok(Some(Self {
            start: mode.bits(0, 11) + offset,
            levels: [
                Level::new(inner, 0, mode.bit(26))?,
                Level::new(middle, 0x8000, mode.bit(25))?,
                Level::new(outer, 0xC000, mode.bit(24))?,
            ],
            restarts: format.bit(26),
            order,
        }))
    }

    /// The address in the buffer for the index of each loop.
    pub(super) fn address(&self, turn: [u32; LEVELS]) -> u32 {
        let [inner, middle, outer] = turn;
        let inner = match self.order {
            Order::Forward => inner,
            Order::Backward => self.levels[0].count - 1 - inner,
            Order::ReversedBits => inner.reverse_bits() >> (u32::BITS - REVERSED_BITS),
        };
        let steps = self.levels.iter().zip([inner, middle, outer]);
        let moved: u32 = steps.map(|(level, index)| level.step * index).sum();
        self.start + moved
    }

    /// The generators of a run must have the same loops.
    pub(super) fn shape(&self) -> [u32; LEVELS] {
        self.levels.map(|level| level.count)
    }
}

impl Order {
    fn new(format: Word, place: Word) -> Result<Self, Fault> {
        if place.bits(0, 19) != 0x3_0000 || place.bits(22, 10) != 0 {
            place.check(
                place.value == REVERSED && !format.bit(28),
                "the order of the addresses",
            )?;
            return Ok(Self::ReversedBits);
        }
        Ok(if format.bit(28) {
            Self::Backward
        } else {
            Self::Forward
        })
    }
}

impl Level {
    /// The word has the step and the last offset. A level with one turn can have no mark.
    fn new(word: Word, mark: u32, has_step: bool) -> Result<Self, Fault> {
        if word.value == 0 {
            return Ok(Self { count: 1, step: 0 });
        }
        word.require(0xC000, mark)?;
        let step = word.bits(16, 16);
        let last = word.bits(0, 14);
        let is_known = last == 0 || step != 0 && last.is_multiple_of(step);
        word.check(is_known, "the step of a loop")?;
        Ok(Self {
            count: last.checked_div(step).unwrap_or(0) + 1,
            step: if has_step { step } else { 0 },
        })
    }
}
