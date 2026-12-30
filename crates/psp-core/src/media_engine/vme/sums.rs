//! How the outputs join the results of the elements.
//! See docs/hardware/vme.md#sums-of-the-elements

use super::fields::{ELEMENTS, Word};
use crate::fault::Fault;

/// The factor of each element: 1, -1 or 0.
pub(super) type Terms = [i32; ELEMENTS];

/// We know only full values of the three words, and not their fields.
#[derive(Clone, Copy)]
pub(super) struct Sums {
    words: [u32; 3],
    /// The cycles from the inputs of the elements to each output.
    pub(super) data: [u32; ELEMENTS],
    /// The elements for the output that goes to each buffer.
    pub(super) terms: [Terms; ELEMENTS],
}

const A: Terms = [1, 0, 0, 0];
const B: Terms = [0, 1, 0, 0];
const C: Terms = [0, 0, 1, 0];
const D: Terms = [0, 0, 0, 1];
const A_AND_B: Terms = [1, 1, 0, 0];
const C_AND_D: Terms = [0, 0, 1, 1];
const ALL: Terms = [1; ELEMENTS];
const NONE: Terms = [0; ELEMENTS];
/// No generator can have this value, so an output that has no sum is a fault.
const NO_DATA: u32 = u32::MAX;
const TRANSFORM: [u32; 3] = [0x2060_0155, 0x2060_0100, 0x3060_0450];

/// Only buffer 1 has an output.
const ONLY_1: [u32; ELEMENTS] = [NO_DATA, 6, NO_DATA, NO_DATA];
const SUM_IN_1: [Terms; ELEMENTS] = [NONE, A_AND_B, NONE, NONE];

const KNOWN: [Sums; 13] = [
    Sums::new([0, 0, 0], [6; 4], [A, B, C, D]),
    Sums::new(
        [0x0060_0844, 0x0060_0100, 0],
        [6; 4],
        [[1, -1, 0, 0], [1, -1, 0, 0], C_AND_D, C_AND_D],
    ),
    Sums::new(
        [0x0060_0811, 0x0060_0100, 0],
        [6; 4],
        [A_AND_B, A_AND_B, [0, 0, 1, -1], [0, 0, 1, -1]],
    ),
    Sums::new([0x0060_0188, 0x0060_0100, 0x0060_0100], [7; 4], [ALL; 4]),
    Sums::new(
        [0x0060_0170, 0x0060_0100, 0x0060_2000],
        [6, 7, NO_DATA, NO_DATA],
        [A_AND_B, C_AND_D, NONE, NONE],
    ),
    Sums::new(
        [0x0060_0109, 0x0060_0800, 0x0060_2000],
        [NO_DATA, NO_DATA, 7, 6],
        [NONE, NONE, A_AND_B, C_AND_D],
    ),
    Sums::new([0x0060_0810, 0x8000, 0x0060_2000], ONLY_1, SUM_IN_1),
    Sums::new([0x0060_0810, 0x8000, 0], ONLY_1, SUM_IN_1),
    Sums::new(
        [0x0060_0890, 0x0060_0800, 0x0060_3000],
        [7, 6, NO_DATA, NO_DATA],
        [[0, 0, 1, -1], A_AND_B, NONE, NONE],
    ),
    Sums::new(
        [0xC060_0100, 0x8050, 0],
        [NO_DATA, NO_DATA, 6, 6],
        [NONE, NONE, C_AND_D, [0, 0, 1, -1]],
    ),
    Sums::new(
        [0xC060_0100, 0xC060_0155, 0],
        [6; 4],
        [A_AND_B, [1, -1, 0, 0], C, D],
    ),
    // One result goes to two buffers.
    Sums::new([0x80BB, 0x8000, 0x2000], [7, 7, 4, 4], [A, C, A, C]),
    Sums::new(TRANSFORM, [NO_DATA; 4], [NONE; 4]),
];

impl Sums {
    const fn new(words: [u32; 3], data: [u32; ELEMENTS], terms: [Terms; ELEMENTS]) -> Self {
        Self { words, data, terms }
    }

    pub(super) fn find(words: [Word; 3]) -> Result<Self, Fault> {
        let values = words.map(|word| word.value);
        if let Some(sums) = KNOWN.iter().find(|known| known.words == values) {
            return Ok(*sums);
        }
        let first = KNOWN.iter().find(|known| known.words[0] == values[0]);
        let expected = first.map_or([!values[0]; 3], |known| known.words);
        let mut different = words.iter().zip(expected);
        let word = different.find(|(word, expected)| word.value != *expected);
        let word = word.map_or(words[0], |(word, _)| *word);
        Err(word.fault("the sums of the elements"))
    }

    pub(super) fn is_transform(&self) -> bool {
        self.words == TRANSFORM
    }
}
