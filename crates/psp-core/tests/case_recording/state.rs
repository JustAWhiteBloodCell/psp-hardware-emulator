//! The registers and the memory of one case. See `tools/case_record/README.md#state`

use std::ops::Range;

/// The registers that a case can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The CPU, the FPU and the memory.
    Scalar,
    /// All these, and the VFPU.
    Vector,
}

/// The place of each part in a state.
pub const GENERAL: Range<usize> = 0..4;
pub const HI: usize = 4;
pub const LO: usize = 5;
pub const LINK: usize = 6;
pub const FLOATS: Range<usize> = 7..11;
pub const FPU_STATUS: usize = 11;
pub const MEMORY: Range<usize> = 12..20;
pub const VECTORS: Range<usize> = 20..148;
pub const CONTROLS: Range<usize> = 148..160;

/// The first general register is `$2`.
pub const FIRST_GENERAL: usize = 2;
/// The prefixes S, T and D, the condition bits, and the state of the random numbers.
pub const CONTROL_NUMBERS: [u32; 12] = [0, 1, 2, 3, 8, 9, 10, 11, 12, 13, 14, 15];

impl Kind {
    pub fn from_number(number: u32) -> Option<Self> {
        match number {
            0 => Some(Self::Scalar),
            1 => Some(Self::Vector),
            _ => None,
        }
    }

    /// The number of words in a state.
    pub fn size(self) -> usize {
        match self {
            Self::Scalar => MEMORY.end,
            Self::Vector => CONTROLS.end,
        }
    }
}

/// The matrix, the column and the row of a VFPU register.
pub fn vector_place(index: usize) -> [u32; 3] {
    let index = index as u32;
    [index / 16, index / 4 % 4, index % 4]
}

/// The name of a word, for a report.
pub fn name(place: usize) -> String {
    match place {
        HI => "HI".to_owned(),
        LO => "LO".to_owned(),
        LINK => "link".to_owned(),
        FPU_STATUS => "FCR31".to_owned(),
        _ if GENERAL.contains(&place) => format!("${}", place + FIRST_GENERAL),
        _ if FLOATS.contains(&place) => format!("$f{}", place - FLOATS.start),
        _ if MEMORY.contains(&place) => format!("memory {}", place - MEMORY.start),
        _ if VECTORS.contains(&place) => {
            let [matrix, column, row] = vector_place(place - VECTORS.start);
            format!("S{matrix}{column}{row}")
        }
        _ => format!("control {}", CONTROL_NUMBERS[place - CONTROLS.start] + 128),
    }
}

#[test]
fn each_word_has_its_name() {
    let names = [0, 3, 6, 10, 19, 20, 27, 147, 148, 159].map(name);
    let expected = [
        "$2",
        "$5",
        "link",
        "$f3",
        "memory 7",
        "S000",
        "S013",
        "S733",
        "control 128",
        "control 143",
    ];
    assert_eq!(names, expected);
}
