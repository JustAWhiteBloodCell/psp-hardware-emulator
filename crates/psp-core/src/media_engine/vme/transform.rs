//! The Fourier transform with 64 complex values. See docs/hardware/vme.md#transform

use super::{
    addresses,
    arithmetic::{add, multiply},
    element::{Element, Operation, Source},
    fields::{ELEMENTS, Words},
    memory::{BUFFER, GROUP, VmeMemory},
};
use crate::fault::Fault;

const STAGES: u32 = 6;
const SIZE: u32 = 1 << STAGES;
/// The buffer of the real and the imaginary part, for even addresses.
const PARTS: [u32; 2] = [0, 2];
const MAP: u32 = 0x3210;
/// All words of a generator after its mode.
const GENERATOR: [u32; addresses::WORDS - 1] = [
    0x03FF_0000,
    0x0001_0005,
    0x0001_4000,
    0x0002_0000,
    0x8003_0000,
];

/// The values stay in their place, and the factors are in the buffers from 0x8000.
pub(super) struct Transform {
    factors: u32,
    values: u32,
    /// The rounding and the limits are the same for all elements.
    element: Element,
}

type Complex = [i32; 2];

impl Transform {
    pub(super) fn new(words: &Words<'_>) -> Result<Self, Fault> {
        for map in [0x70, 0x74, 0x78] {
            let map = words.get(map);
            map.check(map.value == MAP, "a map of a transform")?;
        }
        for offset in [0x10, 0x14, 0x18, 0x1C] {
            words.get(offset).require(u32::MAX, 0)?;
        }
        let elements = words.elements()?;
        let [first, ..] = elements;
        for (index, element) in elements[..ELEMENTS].iter().enumerate() {
            let word = words.get(4 * index as u32);
            let is_known = element.operation == Operation::Product
                && (element.front, element.back)
                    == (Some(Source::Front(index)), Source::Back(index % 2 * 2 + 1))
                && element.has_arithmetic_of(&first);
            word.check(is_known, "an element of a transform")?;
        }
        let start = |kind, size| {
            let mode = words.generator(0, kind)[0];
            let start = mode.bits(0, 11);
            let is_inside = start + size <= BUFFER;
            mode.check(is_inside, "the first address of a transform")?;
            Ok(start)
        };
        let transform = Self {
            factors: start(0, SIZE / 2)?,
            values: start(1, SIZE)?,
            element: first,
        };
        transform.check_generators(words)?;
        Ok(transform)
    }

    /// The odd buffers have the odd half of the values.
    fn check_generators(&self, words: &Words<'_>) -> Result<(), Fault> {
        for buffer in 0..ELEMENTS as u32 {
            let half = (buffer & 1) << 16;
            let modes = [
                0x8001_0000 | self.factors,
                0x8000_0000 | half | self.values,
                0x8008_0000 | half | self.values,
            ];
            for (kind, mode) in (0..).zip(modes) {
                let [a, b, c, d, e] = GENERATOR;
                let expected = [mode, a, b, c, d, e];
                for (word, expected) in words.generator(buffer, kind).iter().zip(expected) {
                    word.check(word.value == expected, "a generator of a transform")?;
                }
            }
        }
        Ok(())
    }

    /// The first stage joins neighbors, and each subsequent stage doubles the distance.
    pub(super) fn run(&self, memory: &mut VmeMemory) -> Result<(), Fault> {
        let mut values = [[0; 2]; SIZE as usize];
        for (index, value) in (0..).zip(&mut values) {
            *value = self.read(memory, index)?;
        }
        for stage in 0..STAGES {
            let distance = 1 << stage;
            for first in (0..SIZE).filter(|index| index & distance == 0) {
                let turn = (first & (distance - 1)) << (STAGES - 1 - stage);
                let factors = self.factors(memory, turn)?;
                let [first, second] = [first, first + distance].map(|index| index as usize);
                let moved = self.rotate(factors, values[second]);
                let start = values[first];
                values[first] = [add(start[0], moved[0]), add(start[1], moved[1])];
                values[second] = [add(start[0], -moved[0]), add(start[1], -moved[1])];
            }
        }
        for (index, value) in (0..).zip(values) {
            self.write(memory, index, value)?;
        }
        Ok(())
    }

    /// The products of the four elements, and their two sums.
    fn rotate(&self, factors: [i32; ELEMENTS], [real, imaginary]: Complex) -> Complex {
        let product = |index: usize, value| multiply(&self.element, factors[index], value);
        [
            add(product(0, real), -product(1, imaginary)),
            add(product(2, real), product(3, imaginary)),
        ]
    }

    fn factors(&self, memory: &VmeMemory, turn: u32) -> Result<[i32; ELEMENTS], Fault> {
        let mut factors = [0; ELEMENTS];
        for (buffer, factor) in (0..).zip(&mut factors) {
            *factor = memory.number(GROUP + BUFFER * buffer + self.factors + turn)?;
        }
        Ok(factors)
    }

    fn read(&self, memory: &VmeMemory, index: u32) -> Result<Complex, Fault> {
        let [real, imaginary] = PARTS.map(|part| memory.number(self.address(part, index)));
        Ok([real?, imaginary?])
    }

    /// The hardware possibly uses the same address in the other half for its other values.
    fn write(&self, memory: &mut VmeMemory, index: u32, value: Complex) -> Result<(), Fault> {
        for (part, value) in PARTS.into_iter().zip(value) {
            let address = self.address(part, index);
            memory.set_number(address, value)?;
            memory.forget_word(address ^ BUFFER);
        }
        Ok(())
    }

    fn address(&self, part: u32, index: u32) -> u32 {
        BUFFER * (part + index % 2) + self.values + index
    }
}
