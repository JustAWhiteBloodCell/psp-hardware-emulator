//! The sources of the inputs of an element. See docs/hardware/vme.md#more-fields

use super::{
    Chip,
    run::{BACK, FRONT, OUTPUT, TABLES, elements, field},
};

/// The distance between the generators of two buffers.
const NEXT_BUFFER: u32 = 0x48;
/// The front input comes from a back buffer.
const FROM_BACK: u32 = 1 << 30;

/// Two back buffers and no front buffer.
#[test]
fn a_front_input_can_come_from_a_back_buffer() {
    let mut chip = Chip::new();
    chip.put(0, &[2, 3, 4]);
    chip.put(0x800, &[-10, 9]);
    chip.configure(&elements(0x8000));
    chip.separate_buffers();
    for (offset, value) in [
        (0, 0x0220_0C00 | FROM_BACK | 1 << 28),
        (BACK, 0x8400_0000),
        (BACK + 4, 0x0001_0002),
        // The address of the second buffer does not move.
        (BACK + NEXT_BUFFER, 0x8000_0000),
        (BACK + NEXT_BUFFER + 4, 0x0001_0002),
        (OUTPUT, 0x8406_0040),
        (OUTPUT + 4, 0x0001_0002),
    ] {
        chip.set(offset, value);
    }
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [-20, -30, -40, 0]);
}

#[test]
fn a_sum_of_two_inputs_has_the_limit() {
    let largest = 0x7F_FFFF;
    for (bits, front, back, expected) in [
        (0xC00, 5, 3, 8),
        (0xC00, -5, 3, -2),
        (0xC00, 1, largest, largest),
        (0xC00, -2, -largest, -largest - 1),
    ] {
        let mut chip = Chip::new();
        chip.put(0, &[back]);
        chip.put(TABLES, &[front]);
        chip.configure(&elements(0x0002_0000 | bits));
        for (offset, value) in [
            (FRONT, 0x8000_0000),
            (BACK, 0x8000_0000),
            (OUTPUT, 0x8006_0040),
        ] {
            chip.set(offset, value);
        }
        chip.run_configuration().unwrap();
        assert_eq!(chip.words(0x40), [expected], "{front} {back}");
    }
}

#[test]
fn an_unknown_source_is_a_fault() {
    let mut chip = Chip::new();
    let word = 0x0220_0C00 | 3 << 30;
    chip.configure(&elements(0x8000));
    chip.set(0, word);
    let what = "the source of the front input";
    assert_eq!(chip.run_configuration(), field(what, 0, word));
}
