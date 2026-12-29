//! The copies with lines and steps. See docs/hardware/media-engine.md#copies-with-lines

use super::{COMMAND, Chip, DEVICE, LOCAL_ADDRESS, UNITS, VME_ADDRESS, unsupported};
use psp_core::warning::Warning;

const LINE_STEP: u32 = 0x20;
const ROW: u32 = 0x24;
const STEPS: u32 = 0x28;
const TO_VME: u32 = 0x50;
const FROM_VME: u32 = 0x58;
const HALVES_FROM_VME: u32 = 0x5A;
const BYTES_FROM_VME: u32 = 0x5B;
/// One word from each buffer of a group, and then the next word.
const FOUR_BUFFERS: [(u32, u32); 2] = [(ROW, 3), (STEPS, 0x0001_0800)];
const RAM: u32 = 0x0800_1000;

impl Chip {
    /// Copies this number of units and lines with one word from each of the four buffers.
    fn copy(&mut self, command: u32, units: u32, line_step: u32, start: u32) {
        self.run(&FOUR_BUFFERS).unwrap();
        self.run(&[
            (LOCAL_ADDRESS, 0x4000_0000 | RAM),
            (UNITS, units),
            (VME_ADDRESS, start),
            (LINE_STEP, line_step),
            (COMMAND, command),
        ])
        .unwrap();
    }
}

#[test]
fn a_copy_divides_the_words_between_four_buffers() {
    let mut chip = Chip::new();
    for unit in 0..7 {
        chip.store(RAM + 4 * unit, 1 + unit).unwrap();
    }
    chip.copy(TO_VME, 5, 0, 0x8020);
    let rows = [0x8020, 0x8820, 0x9020, 0x9820].map(|at| [chip.word(at), chip.word(at + 1)]);
    assert_eq!(rows, [[1, 5], [2, 6], [3, 0], [4, 0]]);
}

#[test]
fn a_copy_collects_the_words_of_four_buffers() {
    let mut chip = Chip::new();
    for unit in 0..6 {
        let address = 0x4C0 + 0x800 * (unit % 4) + unit / 4;
        chip.store(0x0400_0000 + 4 * address, 0xFFFF_FFF0 + unit)
            .unwrap();
    }
    chip.store(RAM + 20, 7).unwrap();
    chip.copy(FROM_VME, 4, 0, 0x4C0);
    let words: Vec<u32> = (0..6).map(|unit| chip.read(RAM + 4 * unit)).collect();
    let expected = [
        0xFFFF_FFF0,
        0xFFFF_FFF1,
        0xFFFF_FFF2,
        0xFFFF_FFF3,
        0xFFFF_FFF4,
        7,
    ];
    assert_eq!(words, expected);
}

/// The program makes the RAM 0 in this manner, with a word that is 0.
#[test]
fn a_copy_without_steps_repeats_one_word() {
    let mut chip = Chip::new();
    chip.store(0x0402_7000, 9).unwrap();
    chip.run(&[
        (LOCAL_ADDRESS, 0x4000_0000),
        (UNITS, 0x1EEF),
        (VME_ADDRESS, 0x9C00),
        (LINE_STEP, 0),
        (ROW, 0xFFFE),
        (STEPS, 0),
        (COMMAND, FROM_VME),
    ])
    .unwrap();
    assert_eq!([0, 0x7BBC, 0x7BC0].map(|at| chip.read(at)), [9, 9, 0]);
}

/// Each line has one sample, so the samples of the other channel stay.
#[test]
fn the_lines_of_halves_are_for_one_channel() {
    let mut chip = Chip::new();
    for (buffer, value) in [0x7FFF, 0xFFFF_8000, 2, 3].into_iter().enumerate() {
        chip.store(0x0400_1520 + 0x2000 * buffer as u32, value)
            .unwrap();
        chip.store(RAM + 4 * buffer as u32, 0x5555_5555).unwrap();
    }
    chip.store(0x0400_1524, 4).unwrap();
    chip.copy(HALVES_FROM_VME, 0x0004_0000, 4, 0x548);
    let words = [0, 4, 8, 12, 16].map(|offset| chip.read(RAM + offset));
    let expected = [0x5555_7FFF, 0x5555_8000, 0x5555_0002, 0x5555_0003, 4];
    assert_eq!(words, expected);
}

/// The second channel starts 2 bytes after the first one.
#[test]
fn only_halves_can_start_between_two_words() {
    let mut chip = Chip::new();
    chip.store(0x0400_1520, 0x1234).unwrap();
    chip.run(&FOUR_BUFFERS).unwrap();
    chip.run(&[
        (LOCAL_ADDRESS, 0x4000_0002 | RAM),
        (UNITS, 0),
        (VME_ADDRESS, 0x548),
        (LINE_STEP, 4),
        (COMMAND, HALVES_FROM_VME),
    ])
    .unwrap();
    assert_eq!(chip.read(RAM), 0x1234_0000);
    for command in [TO_VME, FROM_VME, BYTES_FROM_VME, 0x40, 0x05, 0x1D] {
        let fault = unsupported("the command with a local address of halves", command);
        assert_eq!(chip.write(COMMAND, command), fault);
    }
    let odd = 0x4000_0001 | RAM;
    let fault = unsupported("the local address", odd);
    assert_eq!(chip.write(LOCAL_ADDRESS, odd), fault);
}

/// The MP3 decoder makes the RAM 0 in this manner.
#[test]
fn a_copy_of_bytes_changes_one_byte_for_each_unit() {
    let mut chip = Chip::new();
    for offset in [0, 4, 8] {
        chip.store(RAM + offset, 0x5555_5555).unwrap();
    }
    chip.copy(BYTES_FROM_VME, 0x0001_0002, 5, 0x548);
    let words = [0, 4, 8].map(|offset| chip.read(RAM + offset));
    assert_eq!(words, [0x5500_0000, 0x0000_0055, 0x5555_5555]);
    assert_eq!(chip.engine.warnings(), []);
}

/// We do not know which bits of a word the RAM gets.
#[test]
fn a_copy_of_bytes_that_are_not_0_gives_a_warning() {
    let mut chip = Chip::new();
    for (buffer, value) in [0x0012_3456, 0, 0xFFFF_FF00].into_iter().enumerate() {
        chip.store(0x0400_1520 + 0x2000 * buffer as u32, value)
            .unwrap();
    }
    chip.copy(BYTES_FROM_VME, 3, 0, 0x548);
    assert_eq!(chip.read(RAM), 0x0000_0056);
    let expected = Warning {
        device: DEVICE,
        what: "copied only the low 8 bits of a word that is not 0, for command".into(),
        value: BYTES_FROM_VME,
        count: 2,
    };
    assert_eq!(chip.engine.warnings(), [expected]);
}

#[test]
fn a_form_that_the_program_does_not_use_is_a_fault() {
    let mut chip = Chip::new();
    for (offset, what, value) in [
        (LINE_STEP, "the step between two lines", 0x1_0000),
        (ROW, "the number of words in a row", 0x1_0000),
        (COMMAND, "the command", 0x52),
    ] {
        assert_eq!(chip.write(offset, value), unsupported(what, value));
    }
    for command in [TO_VME, FROM_VME, HALVES_FROM_VME, BYTES_FROM_VME] {
        let what = "the command without its parameters";
        assert_eq!(chip.write(COMMAND, command), unsupported(what, command));
    }
    chip.run(&FOUR_BUFFERS).unwrap();
    chip.run(&[
        (LOCAL_ADDRESS, 0x4000_0000 | RAM),
        (UNITS, 0x0001_0001),
        (VME_ADDRESS, 0),
        (LINE_STEP, 2),
    ])
    .unwrap();
    let what = "the lines of the copy with a step of";
    assert_eq!(chip.run(&[(COMMAND, FROM_VME)]), unsupported(what, 2));
}

/// Only the copies with steps have lines.
#[test]
fn a_fill_with_lines_is_a_fault() {
    let mut chip = Chip::new();
    chip.run(&[(UNITS, 0x0001_0000), (VME_ADDRESS, 0)]).unwrap();
    let fault = unsupported("the number of units", 0x0001_0000);
    assert_eq!(chip.write(COMMAND, super::CLEAR), fault);
}
