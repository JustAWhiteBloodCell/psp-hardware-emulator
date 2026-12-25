//! The sequence of addresses for one input or output. See docs/hardware/vme.md#address-generators

use super::fields::Word;
use crate::fault::Fault;

pub(super) const WORDS: usize = 6;
/// The words of a generator that has no work.
const NO_WORK: [u32; WORDS] = [0, 0, 0x8000, 0xC000, 0x0002_0000, 0x0003_0000];
const LEVELS: usize = 3;
const REVERSED: u32 = 0x2003_0006;
const REVERSED_BITS: u32 = 6;
/// A limit of the emulator, so that no configuration stops it for a long time. The program uses
/// 3,072 turns.
const LARGEST_RUN: u64 = 0x2000;

/// One loop. Level 0 is the innermost one.
#[derive(Clone, Copy)]
struct Level {
    count: u32,
    /// What each turn adds to the address.
    step: u32,
    is_backward: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Generator {
    start: u32,
    levels: [Level; LEVELS],
    /// The number of turns in one sum. After them, the accumulator starts again.
    pub(super) sum: Option<u32>,
    /// The index of the innermost loop has its bits in the reversed order.
    has_reversed_bits: bool,
}

impl Generator {
    /// Returns nothing for a generator that has no work.
    pub(super) fn new(words: [Word; WORDS], data: u32) -> Result<Option<Self>, Fault> {
        let [mode, inner, middle, outer, format, place] = words;
        // Bit 31 is the permission. The other words of a generator without it have no function.
        if !mode.bit(31) && (mode.value == 0x0400_0000 || words.map(|word| word.value) == NO_WORK) {
            return Ok(None);
        }
        // Bits 24 to 26 permit the steps.
        mode.require(0xF8F0_F800, 0x8000_0000)?;
        mode.check(mode.bits(16, 4) == data, "the data of a generator")?;
        format.require(0x88FF_F800, 0x0002_0000)?;
        let has_reversed_bits = place.value == REVERSED && !format.bit(28);
        let is_known = has_reversed_bits || place.value & 0xFFC7_FFFF == 0x0003_0000;
        place.check(is_known, "the order of the addresses")?;
        let offset = format.bits(0, 11);
        let levels_with_offset = place.bits(19, 3).count_ones();
        let is_known = levels_with_offset == 1 || levels_with_offset == 0 && offset == 0;
        place.check(is_known, "the level of an offset")?;
        let levels = [
            Level::new(inner, 0, mode.bit(26), format.bit(28))?,
            Level::new(middle, 0x8000, mode.bit(25), format.bit(29))?,
            Level::new(outer, 0xC000, mode.bit(24), format.bit(30))?,
        ];
        let turns: u64 = levels.iter().map(|level| u64::from(level.count)).product();
        inner.check(turns <= LARGEST_RUN, "the turns of a generator")?;
        let has_index = !has_reversed_bits || levels[0].count <= 1 << REVERSED_BITS;
        place.check(has_index, "the order of the addresses")?;
        let sum = match format.bits(24, 3) {
            0b000 => None,
            0b100 => Some(levels[0].count),
            0b110 => Some(levels[0].count * levels[1].count),
            _ => return Err(format.fault("the end of a sum")),
        };
        Ok(Some(Self {
            start: mode.bits(0, 11) + offset,
            levels,
            sum,
            has_reversed_bits,
        }))
    }

    /// The address in the buffer for this turn of the run.
    pub(super) fn address(&self, turn: u32) -> u32 {
        let mut rest = turn;
        let mut address = self.start;
        for (number, level) in self.levels.iter().enumerate() {
            let index = rest % level.count;
            rest /= level.count;
            address += level.step
                * match (level.is_backward, number == 0 && self.has_reversed_bits) {
                    (true, _) => level.count - 1 - index,
                    (false, true) => index.reverse_bits() >> (u32::BITS - REVERSED_BITS),
                    (false, false) => index,
                };
        }
        address
    }

    /// The generators of a run can have different loops, but the same number of turns.
    pub(super) fn turns(&self) -> u32 {
        self.levels.iter().map(|level| level.count).product()
    }
}

impl Level {
    /// The word has the step and the last offset. A level with one turn can have no mark.
    fn new(word: Word, mark: u32, has_step: bool, is_backward: bool) -> Result<Self, Fault> {
        if word.value == 0 {
            return Ok(Self {
                count: 1,
                step: 0,
                is_backward,
            });
        }
        word.require(0xC000, mark)?;
        let step = word.bits(16, 16);
        let last = word.bits(0, 14);
        let is_known = last == 0 || step != 0 && last.is_multiple_of(step);
        word.check(is_known, "the step of a loop")?;
        Ok(Self {
            count: last.checked_div(step).unwrap_or(0) + 1,
            step: if has_step { step } else { 0 },
            is_backward,
        })
    }
}
