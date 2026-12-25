//! How the outputs join the results of the elements.
//! See docs/hardware/vme.md#sums-of-the-elements

use super::fields::{ELEMENTS, Word};
use crate::fault::Fault;

/// The factor of each element: 1, -1 or 0.
pub(super) type Terms = [i32; ELEMENTS];

/// We know only full values of the three words, and not their fields.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sums {
    /// Each output has its own element.
    None,
    /// The first difference is A - B, and the second sum is C + D.
    DifferenceAndSum,
    SumAndDifference,
    All,
    Transform,
}

const KNOWN: [([u32; 3], Sums); 5] = [
    ([0, 0, 0], Sums::None),
    ([0x0060_0844, 0x0060_0100, 0], Sums::DifferenceAndSum),
    ([0x0060_0811, 0x0060_0100, 0], Sums::SumAndDifference),
    ([0x0060_0188, 0x0060_0100, 0x0060_0100], Sums::All),
    ([0x2060_0155, 0x2060_0100, 0x3060_0450], Sums::Transform),
];

impl Sums {
    pub(super) fn new(words: [Word; 3]) -> Result<Self, Fault> {
        let values = words.map(|word| word.value);
        let known = KNOWN.iter().find(|(known, _)| *known == values);
        known.map(|&(_, sums)| sums).ok_or_else(|| {
            let first = KNOWN.iter().find(|(known, _)| known[0] == values[0]);
            let expected = first.map_or([!values[0]; 3], |&(known, _)| known);
            let mut different = words.iter().zip(expected);
            let word = different.find(|(word, expected)| word.value != *expected);
            word.map_or(words[0], |(word, _)| *word)
                .fault("the sums of the elements")
        })
    }

    /// The value in the generator of an output that gets these sums.
    pub(super) fn output_data(self) -> u32 {
        match self {
            Self::None | Self::DifferenceAndSum | Self::SumAndDifference => 6,
            Self::All => 7,
            Self::Transform => 8,
        }
    }

    /// The elements for the output that goes to this buffer.
    pub(super) fn terms(self, buffer: usize) -> Terms {
        let is_first = buffer < 2;
        match self {
            Self::DifferenceAndSum if is_first => [1, -1, 0, 0],
            Self::SumAndDifference if is_first => [1, 1, 0, 0],
            Self::DifferenceAndSum => [0, 0, 1, 1],
            Self::SumAndDifference => [0, 0, 1, -1],
            Self::All => [1; ELEMENTS],
            Self::None | Self::Transform => std::array::from_fn(|index| (index == buffer).into()),
        }
    }
}
