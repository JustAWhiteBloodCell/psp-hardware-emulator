//! The four address ranges of the graphics memory. See
//! docs/hardware/graphics-memory.md#second-range

use crate::address::PhysAddr;
use std::ops::Range;

const START: u32 = 0x0400_0000;
const RANGE: u32 = 0x0020_0000;
const RANGES: u32 = 4;

/// The width of the address translation. It selects the sequence of the second and the fourth range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Width(u32);

impl Width {
    /// The translation is off.
    pub const OFF: Self = Self(0);
    /// So many bytes stay together, in each range and for each width.
    pub const UNIT: u32 = 0x20;

    /// The register has half of the width. The console has only these five values.
    pub const fn from_register(value: u32) -> Option<Self> {
        match value {
            0 | 0x100 | 0x200 | 0x400 | 0x800 => Some(Self(value * 2)),
            _ => None,
        }
    }

    /// The address in the first range of the byte that this address shows. The result is nothing if
    /// the address is not in a range.
    pub fn place(self, at: PhysAddr) -> Option<PhysAddr> {
        let from_start = at.0.checked_sub(START)?;
        let offset = from_start % RANGE;
        let place = match from_start / RANGE {
            0 | 2 => offset,
            1 => offset ^ self.changed_bits(),
            3 => self.rotate(offset) ^ self.changed_bits(),
            _ => return None,
        };
        Some(PhysAddr(START + place))
    }

    /// The second and the fourth range do not show the bytes in the sequence of the first one.
    pub(crate) fn has_different_sequence(at: PhysAddr) -> bool {
        let number = at.0.checked_sub(START).map(|offset| offset / RANGE);
        matches!(number, Some(1 | 3))
    }

    /// Areas of the first range that contain all bytes that these addresses show. In a range with a
    /// different sequence, an area has complete blocks.
    pub fn areas(self, addresses: &Range<u64>) -> impl Iterator<Item = Range<u64>> + use<> {
        let Range { start, end } = *addresses;
        (0..RANGES).filter_map(move |number| {
            let base = u64::from(START + number * RANGE);
            let first = start.max(base);
            let last = end.min(base + u64::from(RANGE));
            let block = if number % 2 == 0 { 1 } else { self.block() };
            let to_first_range = |at: u64| at - base + u64::from(START);
            (first < last).then(|| {
                to_first_range(first / block * block)..to_first_range(last.next_multiple_of(block))
            })
        })
    }

    /// A changed place is in the same block.
    fn block(self) -> u64 {
        match self {
            Self::OFF => 0x800,
            Self(width) => 16 * u64::from(width),
        }
    }

    fn changed_bits(self) -> u32 {
        match self {
            Self::OFF => 0x600,
            Self(width) => (8 * width) | 0x40,
        }
    }

    /// Moves some bits up by one. The highest of them becomes the lowest one.
    fn rotate(self, offset: u32) -> u32 {
        let (low, high) = match self {
            Self::OFF => (9, 10),
            Self(width) => (5, width.ilog2() - 1),
        };
        let below_high = (1 << high) - (1 << low);
        let highest = offset >> high & 1;
        offset & !(below_high | 1 << high) | (offset & below_high) << 1 | highest << low
    }
}
