//! The sources of the inputs of an element.
//! See docs/hardware/vme.md#fields-that-only-this-decoder-uses

use super::{
    Chip,
    run::{BACK, FRONT, OUTPUT, TABLES, elements, field, unsupported},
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

/// Element 4 copies buffer 2, and element 0 uses its result. The inputs and the outputs after a
/// result are 3 cycles later.
fn chain(chip: &mut Chip, element: u32) {
    const THIRD: u32 = 2 * NEXT_BUFFER;
    chip.configure(&elements(0x8000));
    chip.separate_buffers();
    for (offset, value) in [
        (0, element),
        (0x10, 0x0300_8000),
        (BACK, 0x8403_0000),
        (BACK + 4, 0x0001_0002),
        (BACK + THIRD, 0x8400_0000),
        (BACK + THIRD + 4, 0x0001_0002),
        (OUTPUT, 0x8409_0040),
        (OUTPUT + 4, 0x0001_0002),
    ] {
        chip.set(offset, value);
    }
}

/// The front input is the result of element 4.
const SUM_WITH_RESULT: u32 = 0xA202_0C00;

#[test]
fn an_element_can_use_the_result_of_another_one() {
    // The back input of the second element is the result of element 4.
    for (element, expected) in [
        (SUM_WITH_RESULT, [11, 22, 33, 0]),
        (0x0500_8000, [10, 20, 30, 0]),
    ] {
        let mut chip = Chip::new();
        chip.put(0, &[1, 2, 3]);
        chip.put(0x1000, &[10, 20, 30]);
        chain(&mut chip, element);
        chip.run_configuration().unwrap();
        assert_eq!(chip.words(0x40), expected, "{element:#x}");
    }
}

/// Bit 27 selects the element with the odd number.
#[test]
fn a_front_input_can_use_an_odd_element() {
    let mut chip = Chip::new();
    chip.put(0, &[1, 2, 3]);
    chip.put(0x1000, &[10, 20, 30]);
    chain(&mut chip, SUM_WITH_RESULT | 1 << 27);
    chip.set(0x10, 0);
    chip.set(0x14, 0x0300_8000);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [11, 22, 33, 0]);
}

#[test]
fn an_input_in_a_different_cycle_is_a_fault() {
    for (offset, value) in [(BACK, 0x8400_0000), (OUTPUT, 0x8406_0040)] {
        let mut chip = Chip::new();
        chain(&mut chip, SUM_WITH_RESULT);
        chip.set(offset, value);
        let what = "the data of a generator";
        assert_eq!(chip.run_configuration(), field(what, offset, value));
    }
}

#[test]
fn a_chain_without_a_start_is_a_fault() {
    for (element, what, value) in [
        (
            0x0400_8000,
            "a chain that needs the result of its own element",
            0,
        ),
        (
            0xB202_0C00,
            "an output of an element without an operation",
            6,
        ),
    ] {
        let mut chip = Chip::new();
        chain(&mut chip, element);
        assert_eq!(chip.run_configuration(), unsupported(what, value));
    }
}

/// The output of a chain is later, so a read of the same word must also be later.
#[test]
fn a_chain_makes_the_earliest_read_later() {
    let mut chip = Chip::new();
    chain(&mut chip, SUM_WITH_RESULT);
    for generator in [BACK, BACK + 2 * NEXT_BUFFER, OUTPUT] {
        chip.set(generator + 4, 0x0001_0007);
    }
    chip.set(OUTPUT, 0x8409_0005);
    let what = "an early read after a write of the word";
    assert_eq!(chip.run_configuration(), unsupported(what, 5));
}

/// The second constant of the element is the shift, and the sign fills the high bits.
#[test]
fn an_element_can_shift_by_its_constant() {
    for (constant, values, expected) in [
        (1, [-5, 5, -1, 0], [-3, 2, -1, 0]),
        (23, [-1, 0x7F_FFFF, -0x80_0000, 1], [-1, 0, -1, 0]),
        (0, [-5, 5, -1, 0], [-5, 5, -1, 0]),
    ] {
        let mut chip = Chip::new();
        chip.put(0, &values);
        chip.configure(&elements(0x000A_C000));
        for (offset, value) in [
            (0x24, constant),
            (BACK, 0x8400_0000),
            (BACK + 4, 0x0001_0003),
            (OUTPUT, 0x8406_0040),
            (OUTPUT + 4, 0x0001_0003),
        ] {
            chip.set(offset, value);
        }
        chip.run_configuration().unwrap();
        assert_eq!(chip.words(0x40), expected, "{constant}");
    }
}

#[test]
fn an_unknown_constant_is_a_fault() {
    for (operation, offset, value, what) in [
        (0x000A_C000, 0x20, 1, "a bit"),
        (0x000A_C000, 0x24, 24, "the constant of a shift"),
        (0x000A_C000, 0x5C, 1, "a bit"),
        (0x0000_8000, 0x24, 1, "a bit"),
    ] {
        let mut chip = Chip::new();
        chip.configure(&elements(operation));
        chip.set(offset, value);
        assert_eq!(chip.run_configuration(), field(what, offset, value));
    }
}

/// The program uses this operation only without the other shift and without a limit.
#[test]
fn a_shift_by_a_constant_has_no_other_field() {
    let mut chip = Chip::new();
    chip.configure(&elements(0x0000_8000));
    chip.set(0, 0x020A_CC00);
    assert_eq!(chip.run_configuration(), field("a bit", 0, 0x020A_CC00));
}

/// Only buffer 1 gets the sum of the elements 0 and 1.
#[test]
fn one_buffer_can_have_the_sum_of_two_elements() {
    for last in [0x0060_2000, 0] {
        let mut chip = Chip::new();
        chip.put(0, &[3]);
        chip.put(0x800, &[40]);
        chip.configure(&elements(0x8000));
        chip.separate_buffers();
        for (offset, value) in [
            (0x60, 0x0060_0810),
            (0x64, 0x0000_8000),
            (0x68, last),
            (BACK, 0x8000_0000),
            (BACK + NEXT_BUFFER, 0x8000_0000),
            (OUTPUT + NEXT_BUFFER, 0x8006_0040),
        ] {
            chip.set(offset, value);
        }
        chip.run_configuration().unwrap();
        assert_eq!([chip.words(0x40), chip.words(0x840)], [[0], [43]]);
    }
}

#[test]
fn an_output_without_a_sum_is_a_fault() {
    let mut chip = Chip::new();
    chip.configure(&elements(0x8000));
    chip.separate_buffers();
    for (offset, value) in [
        (0x60, 0x0060_0810),
        (0x64, 0x0000_8000),
        (BACK, 0x8000_0000),
        (OUTPUT, 0x8006_0040),
    ] {
        chip.set(offset, value);
    }
    let what = "the data of a generator";
    assert_eq!(chip.run_configuration(), field(what, OUTPUT, 0x8006_0040));
}

/// Buffer 0 gets C - D and buffer 1 gets A + B, as the rotation of two values needs it.
#[test]
fn the_sums_can_rotate_two_values() {
    let mut chip = Chip::new();
    for (address, value) in [(0, 1), (0x800, 10), (0x1000, 100), (0x1800, 1000)] {
        chip.put(address, &[value]);
    }
    chip.configure(&elements(0x8000));
    chip.separate_buffers();
    for (offset, value) in [
        (0x60, 0x0060_0890),
        (0x64, 0x0060_0800),
        (0x68, 0x0060_3000),
        (BACK, 0x8000_0000),
        (BACK + NEXT_BUFFER, 0x8000_0000),
        (BACK + 2 * NEXT_BUFFER, 0x8000_0000),
        (BACK + 3 * NEXT_BUFFER, 0x8000_0000),
        (OUTPUT, 0x8007_0040),
        (OUTPUT + NEXT_BUFFER, 0x8006_0040),
    ] {
        chip.set(offset, value);
    }
    chip.run_configuration().unwrap();
    assert_eq!([chip.words(0x40), chip.words(0x840)], [[-900], [11]]);
}

/// The four elements give 1, 10, 100 and 1000. See docs/hardware/vme.md#stereo-of-the-mp3-decoder
#[test]
fn the_sums_can_make_left_and_right() {
    for (second, first_output, expected) in [
        (0x8050, 2, [0, 0, 1100, -900]),
        (0xC060_0155, 0, [11, -9, 100, 1000]),
    ] {
        let mut chip = Chip::new();
        chip.configure(&elements(0x8000));
        chip.separate_buffers();
        for (offset, value) in [(0x60, 0xC060_0100), (0x64, second), (0x68, 0)] {
            chip.set(offset, value);
        }
        for (buffer, value) in [(0, 1), (1, 10), (2, 100), (3, 1000)] {
            chip.put(0x800 * buffer, &[value]);
            chip.set(BACK + NEXT_BUFFER * buffer, 0x8000_0000);
        }
        for buffer in first_output..4 {
            chip.set(OUTPUT + NEXT_BUFFER * buffer, 0x8006_0040);
        }
        chip.run_configuration().unwrap();
        let results = [0, 1, 2, 3].map(|buffer| chip.words::<1>(0x800 * buffer + 0x40)[0]);
        assert_eq!(results, expected, "{second:#x}");
    }
}
