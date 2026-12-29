//! Runs of invented configurations. See docs/hardware/vme.md#run

use super::{COMMAND, Chip};
use psp_core::fault::Fault;

const RUN: u32 = 0x18;
const CONFIGURATION: u32 = 0x040F_8000;
pub(super) const TABLES: u32 = 0x8000;
const DEVICE: &str = "VME configuration";
/// The first word of each generator of buffer 0.
pub(super) const FRONT: u32 = 0x84;
pub(super) const BACK: u32 = 0x9C;
pub(super) const OUTPUT: u32 = 0xB4;

/// Element 0 with these operation bits. The other elements are the same, with their own buffers.
pub(super) fn elements(bits: u32) -> [(u32, u32); 4] {
    [0, 1, 2, 3].map(|index| (4 * index, 0x0200_0000 | index << 23 | bits))
}

/// All elements with a write of N words from the address 0x40.
const COPY: [(u32, u32); 4] = [
    (BACK, 0x8400_0000),
    (BACK + 4, 0x0001_0003),
    (OUTPUT, 0x8406_0040),
    (OUTPUT + 4, 0x0001_0003),
];

impl Chip {
    /// Writes a configuration in which no generator has work, and then these words.
    pub(super) fn configure(&mut self, words: &[(u32, u32)]) {
        let nothing = [0, 0, 0x8000, 0xC000, 0x0002_0000, 0x0003_0000];
        for (index, offset) in (0x84..0x1A4).step_by(4).enumerate() {
            self.set(offset, nothing[index % 6]);
        }
        self.set(0x80, 0x0688_0688);
        self.change(words);
    }

    /// Each input and output uses the generator of its own buffer. Without this, all use the first.
    pub(super) fn separate_buffers(&mut self) {
        for map in [0x70, 0x74, 0x78] {
            self.set(map, 0x3210);
        }
    }

    fn change(&mut self, words: &[(u32, u32)]) {
        for &(offset, value) in words {
            self.set(offset, value);
        }
    }

    pub(super) fn set(&mut self, offset: u32, value: u32) {
        self.store(CONFIGURATION + offset, value).unwrap();
    }

    pub(super) fn put(&mut self, address: u32, words: &[i32]) {
        for (at, word) in (address..).zip(words) {
            self.store(0x0400_0000 + 4 * at, word.cast_unsigned())
                .unwrap();
        }
    }

    pub(super) fn words<const N: usize>(&mut self, address: u32) -> [i32; N] {
        std::array::from_fn(|index| self.word(address + index as u32).cast_signed())
    }

    pub(super) fn select_other(&mut self) {
        self.run(&[(COMMAND, 0x08)]).unwrap();
    }

    pub(super) fn run_configuration(&mut self) -> Result<(), Fault> {
        self.run(&[(COMMAND, RUN)])
    }
}

pub(super) fn field(what: &'static str, offset: u32, value: u32) -> Result<(), Fault> {
    Err(Fault::Field {
        device: DEVICE,
        what,
        offset,
        value,
    })
}

pub(super) fn unsupported(what: &'static str, value: u32) -> Result<(), Fault> {
    Err(Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    })
}

#[test]
fn four_elements_copy_their_buffers() {
    let mut chip = Chip::new();
    for buffer in 0..4 {
        let first = 10 * buffer as i32;
        chip.put(0x800 * buffer, &[first, -first, first + 1, first + 2, 9]);
    }
    chip.configure(&elements(0x8000));
    chip.change(&COPY);
    chip.run_configuration().unwrap();
    for buffer in 0..4 {
        let first = 10 * buffer as i32;
        let expected = [first, -first, first + 1, first + 2, 0];
        assert_eq!(chip.words(0x800 * buffer + 0x40), expected);
    }
}

/// The middle loop selects the factor, which stays the same in the inner loop.
#[test]
fn each_band_has_its_factor() {
    let mut chip = Chip::new();
    chip.put(0, &[0, 0, 1, 2, 3, 4, 5]);
    chip.put(TABLES + 3, &[10, -20]);
    chip.configure(&elements(0x0020_0C01));
    for (generator, words) in [
        (
            FRONT,
            [0x8200_0003, 0x0001_0001, 0x0001_8001, 0, 0x0002_0000],
        ),
        (
            BACK,
            [0x8600_0000, 0x0001_0001, 0x0002_8002, 0, 0x0002_0002],
        ),
        (
            OUTPUT,
            [0x8606_0000, 0x0001_0001, 0x0002_8002, 0, 0x0002_0010],
        ),
    ] {
        for (offset, word) in (generator..).step_by(4).zip(words) {
            chip.set(offset, word);
        }
        chip.set(generator + 20, 0x0013_0000);
    }
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x10), [5, 10, -30, -40, 0]);
}

#[test]
fn a_sum_starts_again_after_the_inner_loop() {
    let mut chip = Chip::new();
    chip.put(0, &[1, 2, 3]);
    chip.put(0x100, &[4, 5, 6]);
    chip.put(TABLES, &[10, 100]);
    chip.configure(&elements(0x0024_0C00));
    for (generator, words) in [
        (FRONT, [0x8400_0000, 0x0001_0001, 0x0001_8002]),
        (BACK, [0x8600_0000, 0x0100_0100, 0x0001_8002]),
        (OUTPUT, [0x8206_0200, 0x0001_0001, 0x0001_8002]),
    ] {
        for (offset, word) in (generator..).step_by(4).zip(words) {
            chip.set(offset, word);
        }
    }
    chip.set(BACK + 16, 0x0402_0000);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x200), [410, 520, 630, 0]);

    chip.select_other();
    chip.set(BACK + 16, 0x0002_0000);
    let what = "an accumulator without a start in the element";
    assert_eq!(chip.run_configuration(), unsupported(what, 0));
}

#[test]
fn the_largest_magnitude_has_no_sign() {
    let mut chip = Chip::new();
    chip.put(0, &[3, -8, 7]);
    chip.configure(&elements(0x0010_CC00));
    for (offset, value) in [
        (BACK, 0x8400_0000),
        (BACK + 4, 0x0001_0002),
        (BACK + 16, 0x0402_0000),
        (OUTPUT, 0x8006_0040),
        (OUTPUT + 4, 0x0001_0002),
    ] {
        chip.set(offset, value);
    }
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [8, 0]);
}

#[test]
fn a_product_has_a_shift_a_rounding_and_a_limit() {
    let largest = 0x7F_FFFF;
    for (bits, front, back, expected) in [
        (0xC02, 3, 2, 1),
        (0xC42, 3, 2, 2),
        (0xC42, -3, 2, -1),
        (0xC02, -3, 2, -2),
        (0xC40, 5, 1, 5),
        (0xC16, 1 << 22, largest, largest),
        (0xC14, 1 << 22, largest, largest),
        (0xC14, 1 << 22, -largest, -largest - 1),
        (0x014, 1 << 22, largest, -4),
    ] {
        let mut chip = Chip::new();
        chip.put(0, &[back]);
        chip.put(TABLES, &[front]);
        chip.configure(&elements(0x0020_0000 | bits));
        for generator in [FRONT, BACK] {
            chip.set(generator, 0x8000_0000);
        }
        chip.set(OUTPUT, 0x8006_0040);
        chip.run_configuration().unwrap();
        assert_eq!(chip.words(0x40), [expected], "{bits:#x} {front} {back}");
    }
}

#[test]
fn an_unknown_field_is_a_fault() {
    for (offset, value, what) in [
        (0x00, 0x0200_9000, "the operation"),
        (0x04, 0x4280_8000, "a bit"),
        (0x08, 0x0000_8000, "a bit"),
        (0x0C, 0x0380_8400, "the limit of a result"),
        (0x20, 1, "a bit"),
        (0x60, 0x0060_0100, "the sums of the elements"),
        (0x74, 0x4, "a bit"),
        (0x7C, 1, "a bit"),
        (0x80, 0x0688_0689, "a bit"),
        (0x84, 0x0001_0000, "a bit"),
        (BACK, 0x8401_0000, "the data of a generator"),
        (BACK, 0x8400_0800, "a bit"),
        (BACK + 4, 0x0002_0003, "the step of a loop"),
        (BACK + 4, 0x0000_0003, "the step of a loop"),
        (BACK + 8, 0x0001_0003, "a bit"),
        (BACK + 12, 0x0001_4003, "a bit"),
        (BACK + 12, 0x0001_8003, "the turns of a second step"),
        (BACK + 16, 0x0802_0000, "a bit"),
        (BACK + 20, 0x8003_0000, "the order of the addresses"),
        (BACK + 20, 0x0033_0000, "the level of an offset"),
        (OUTPUT, 0x8407_0040, "the data of a generator"),
        (OUTPUT + 16, 0x0002_0001, "the level of an offset"),
    ] {
        let mut chip = Chip::new();
        chip.configure(&elements(0x8000));
        chip.change(&COPY);
        chip.set(offset, value);
        // Only the last word of a generator tells if an offset has its level.
        let at = if (offset, value) == (OUTPUT + 16, 0x0002_0001) {
            OUTPUT + 20
        } else {
            offset
        };
        let value = chip.read(CONFIGURATION + at);
        assert_eq!(
            chip.run_configuration(),
            field(what, at, value),
            "{offset:#x}"
        );
    }
}

#[test]
fn a_run_that_is_not_complete_is_a_fault() {
    for (words, what, value) in [
        (vec![(OUTPUT, 0), (OUTPUT + 4, 0)], "a run with outputs", 0),
        (
            vec![(BACK, 0), (BACK + 4, 0)],
            "no back input for the element",
            0,
        ),
        (vec![(0, 0x0220_0000)], "no front input for the element", 0),
        (
            vec![(BACK + 4, 0x0001_0004)],
            "a different number of turns than",
            4,
        ),
        (
            vec![(BACK, 0x8400_07FD)],
            "an address after the buffer",
            0x800,
        ),
        (
            vec![(OUTPUT, 0x8406_0002)],
            "an early read after a write of the word",
            2,
        ),
    ] {
        let mut chip = Chip::new();
        chip.configure(&elements(0x8000));
        chip.change(&COPY);
        chip.change(&words);
        assert_eq!(chip.run_configuration(), unsupported(what, value));
    }
}

/// The third word has the mark of the middle loop. The steps 0x20 and 0x10 then add to 0x30.
#[test]
fn a_loop_can_have_two_steps() {
    let mut chip = Chip::new();
    chip.put(0, &[1, 2, 3, 4, 5, 6]);
    chip.configure(&elements(0x8000));
    for (offset, value) in [
        (BACK, 0x8400_0000),
        (BACK + 4, 0x0001_0005),
        (OUTPUT, 0x8706_0100),
        (OUTPUT + 4, 0x0001_0001),
        (OUTPUT + 8, 0x0020_8040),
        (OUTPUT + 12, 0x0010_8020),
    ] {
        chip.set(offset, value);
    }
    chip.run_configuration().unwrap();
    let pairs = [0x100, 0x130, 0x160].map(|address| chip.words(address));
    assert_eq!(pairs, [[1, 2, 0], [3, 4, 0], [5, 6, 0]]);
}

#[test]
fn two_steps_of_a_loop_need_the_same_turns() {
    let mut chip = Chip::new();
    chip.configure(&elements(0x8000));
    chip.change(&COPY);
    chip.set(BACK + 8, 0x0020_8040);
    chip.set(BACK + 12, 0x0010_8010);
    let what = "the turns of a second step";
    assert_eq!(
        chip.run_configuration(),
        field(what, BACK + 12, 0x0010_8010)
    );
}
