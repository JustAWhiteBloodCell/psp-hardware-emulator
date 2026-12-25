//! What a run does. See docs/hardware/vme.md#fields

use super::{
    addresses::{self, Generator},
    fields::Word,
};
use crate::fault::Fault;

/// The VME has four elements. Element N writes to buffer N.
pub(super) const ELEMENTS: usize = 4;
const LANES: u32 = ELEMENTS as u32;
const FRONT_MAP: u32 = 0x70;
const BACK_MAP: u32 = 0x74;
const OUTPUT_MAP: u32 = 0x78;
const DELAYS: u32 = 0x80;
const GENERATORS: u32 = 0x84;
const DELAYS_VALUE: u32 = 0x0688_0688;
/// The value for an input or output that goes directly to its element.
const FROM_BUFFER: u32 = 0;
const FROM_ELEMENT: u32 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    /// The back input with no change.
    Pass,
    /// The largest magnitude of the back input.
    LargestMagnitude,
    Product,
    SumOfProducts,
}

impl Operation {
    pub(super) fn has_front(self) -> bool {
        match self {
            Self::Pass | Self::LargestMagnitude => false,
            Self::Product | Self::SumOfProducts => true,
        }
    }

    pub(super) fn accumulates(self) -> bool {
        match self {
            Self::Pass | Self::Product => false,
            Self::LargestMagnitude | Self::SumOfProducts => true,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Element {
    pub(super) operation: Operation,
    /// The buffer of each input.
    pub(super) front: usize,
    pub(super) back: usize,
    pub(super) saturates: bool,
    pub(super) rounds: bool,
    pub(super) shift: u32,
}

/// The generators have the index of their buffer.
pub(super) struct Program {
    pub(super) elements: [Element; ELEMENTS],
    pub(super) fronts: [Option<Generator>; ELEMENTS],
    pub(super) backs: [Option<Generator>; ELEMENTS],
    pub(super) outputs: [Option<Generator>; ELEMENTS],
}

impl Program {
    pub(super) fn new(words: &[u32]) -> Result<Self, Fault> {
        let words = Words(words);
        for offset in (0x10..FRONT_MAP).step_by(4).chain([0x7C]) {
            words.get(offset).require(u32::MAX, 0)?;
        }
        words.get(DELAYS).require(u32::MAX, DELAYS_VALUE)?;
        let [a, b, c, d] = [0, 4, 8, 12].map(|offset| Element::new(words.get(offset)));
        Ok(Self {
            elements: [a?, b?, c?, d?],
            fronts: words.generators(FRONT_MAP, 0, FROM_BUFFER)?,
            backs: words.generators(BACK_MAP, 1, FROM_BUFFER)?,
            outputs: words.generators(OUTPUT_MAP, 2, FROM_ELEMENT)?,
        })
    }
}

impl Element {
    fn new(word: Word) -> Result<Self, Fault> {
        word.require(0xCE40_0000, 0x0200_0000)?;
        let limit = word.bits(7, 5);
        word.check(matches!(limit, 0 | 24), "the limit of a result")?;
        let operation = match word.bits(12, 10) {
            0x008 => Operation::Pass,
            0x10C => Operation::LargestMagnitude,
            0x200 => Operation::Product,
            0x240 => Operation::SumOfProducts,
            _ => return Err(word.fault("the operation")),
        };
        Ok(Self {
            operation,
            front: word.bits(28, 2) as usize,
            back: word.bits(23, 2) as usize,
            saturates: limit != 0,
            rounds: word.bit(6),
            shift: word.bits(0, 6),
        })
    }
}

struct Words<'a>(&'a [u32]);

impl Words<'_> {
    fn get(&self, offset: u32) -> Word {
        Word {
            offset,
            // The configuration has all offsets of this module.
            value: self.0.get(offset as usize / 4).copied().unwrap_or(0),
        }
    }

    /// Each buffer has three generators. The map selects the buffer whose generator each one uses.
    fn generators(
        &self,
        map: u32,
        kind: u32,
        data: u32,
    ) -> Result<[Option<Generator>; ELEMENTS], Fault> {
        let map = self.get(map);
        map.require(0xFFFF_CCCC, 0)?;
        let mut own = [None; ELEMENTS];
        for (buffer, generator) in (0..LANES).zip(&mut own) {
            let first = GENERATORS + 24 * (3 * buffer + kind);
            let words: [Word; addresses::WORDS] =
                std::array::from_fn(|index| self.get(first + 4 * index as u32));
            *generator = Generator::new(words, data)?;
        }
        Ok(std::array::from_fn(|buffer| {
            own[map.bits(4 * buffer as u32, 2) as usize]
        }))
    }
}
