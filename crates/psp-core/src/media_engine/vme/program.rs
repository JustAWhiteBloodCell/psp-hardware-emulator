//! What a run does. See docs/hardware/vme.md#fields

use super::{
    addresses::Generator,
    element::{Element, Operation},
    fields::{ALL_ELEMENTS, ELEMENTS, Words},
    memory::VmeMemory,
    run::run,
    sums::Sums,
    transform::Transform,
};
use crate::fault::Fault;

const SUMS: [u32; 3] = [0x60, 0x64, 0x68];
const FRONT_MAP: u32 = 0x70;
const BACK_MAP: u32 = 0x74;
const OUTPUT_MAP: u32 = 0x78;
const DELAYS: u32 = 0x80;
const DELAYS_VALUE: u32 = 0x0688_0688;

pub(super) enum Program {
    Loops(Box<Loops>),
    Transform(Transform),
}

/// The generators have the index of their buffer.
pub(super) struct Loops {
    pub(super) elements: [Element; ALL_ELEMENTS],
    pub(super) sums: Sums,
    pub(super) fronts: [Option<Generator>; ELEMENTS],
    pub(super) backs: [Option<Generator>; ELEMENTS],
    pub(super) outputs: [Option<Generator>; ELEMENTS],
}

impl Program {
    pub(super) fn new(words: &Words<'_>) -> Result<Self, Fault> {
        for offset in [0x6C, 0x7C] {
            words.get(offset).require(u32::MAX, 0)?;
        }
        words.get(DELAYS).require(u32::MAX, DELAYS_VALUE)?;
        let sums = Sums::find(SUMS.map(|offset| words.get(offset)))?;
        if sums.is_transform() {
            return Transform::new(words).map(Self::Transform);
        }
        Ok(Self::Loops(Box::new(Loops {
            elements: words.elements()?,
            sums,
            fronts: generators(words, FRONT_MAP, 0)?,
            backs: generators(words, BACK_MAP, 1)?,
            outputs: generators(words, OUTPUT_MAP, 2)?,
        })))
    }

    /// The codes of the operations that are a guess.
    pub(super) fn guesses(&self) -> Vec<u32> {
        let elements: &[Element] = match self {
            Self::Loops(loops) => &loops.elements,
            Self::Transform(_) => &[],
        };
        let codes = elements.iter().filter_map(|element| {
            if let Operation::Guess(guess) = element.operation {
                Some(guess.code())
            } else {
                None
            }
        });
        let mut codes: Vec<_> = codes.collect();
        codes.sort_unstable();
        codes.dedup();
        codes
    }

    pub(super) fn run(&self, memory: &mut VmeMemory) -> Result<(), Fault> {
        match self {
            Self::Loops(loops) => run(loops, memory),
            Self::Transform(transform) => transform.run(memory),
        }
    }
}

/// Each buffer has three generators. The map selects the buffer whose generator each one uses.
fn generators(
    words: &Words<'_>,
    map: u32,
    kind: u32,
) -> Result<[Option<Generator>; ELEMENTS], Fault> {
    let map = words.get(map);
    map.require(0xFFFF_CCCC, 0)?;
    let mut own = [None; ELEMENTS];
    for (buffer, generator) in (0..).zip(&mut own) {
        *generator = Generator::new(words.generator(buffer, kind))?;
    }
    Ok(std::array::from_fn(|buffer| {
        own[map.bits(4 * buffer as u32, 2) as usize]
    }))
}
