//! Runs that join the results of the elements. See docs/hardware/vme.md#sums-of-the-elements

use super::{
    Chip,
    run::{BACK, FRONT, OUTPUT, TABLES, elements, field, unsupported},
};
use psp_core::{access::Access, address::PhysAddr};

const SUMS: u32 = 0x60;
const FRONT_MAP: u32 = 0x70;
const ONE: i32 = 1 << 22;

/// One turn with the back inputs 1, 10, 100 and 1000 in the buffers, and the front input 1.
fn one_turn(sums: &[u32], outputs: &[u32]) -> Chip {
    let mut chip = Chip::new();
    for (buffer, value) in [(0, 1), (1, 10), (2, 100), (3, 1000)] {
        chip.put(0x800 * buffer, &[value]);
        chip.put(TABLES + 0x800 * buffer, &[1]);
    }
    chip.configure(&elements(0x0020_0C00));
    for (offset, &value) in (SUMS..).step_by(4).zip(sums) {
        chip.set(offset, value);
    }
    chip.set(FRONT, 0x8000_0000);
    chip.set(BACK, 0x8000_0000);
    let output = if sums.len() == 3 {
        0x8007_0040
    } else {
        0x8006_0040
    };
    for &buffer in outputs {
        chip.set(OUTPUT + 72 * buffer, output);
    }
    chip.set(0x78, 0x3210);
    chip
}

#[test]
fn two_outputs_have_the_sums_of_two_elements() {
    for (sums, buffers, expected) in [
        ([0x60_0844, 0x60_0100], [0, 2], [-9, 1100]),
        ([0x60_0811, 0x60_0100], [1, 3], [11, -900]),
    ] {
        let mut chip = one_turn(&sums, &buffers);
        chip.run_configuration().unwrap();
        let results = buffers.map(|buffer| chip.words::<1>(0x800 * buffer + 0x40)[0]);
        assert_eq!(results, expected);
    }
}

#[test]
fn each_output_has_the_sum_of_all_elements() {
    let mut chip = one_turn(&[0x60_0188, 0x60_0100, 0x60_0100], &[0, 2]);
    chip.run_configuration().unwrap();
    for buffer in [0, 2] {
        assert_eq!(chip.words(0x800 * buffer + 0x40), [1111]);
    }
    assert_eq!(chip.words(0x840), [0]);
}

#[test]
fn the_output_must_select_the_sum_of_all() {
    let mut chip = one_turn(&[0x60_0188, 0x60_0100, 0x60_0100], &[0]);
    chip.set(OUTPUT, 0x8006_0040);
    let fault = field("the data of a generator", OUTPUT, 0x8006_0040);
    assert_eq!(chip.run_configuration(), fault);
}

#[test]
fn a_sum_has_a_limit() {
    let mut chip = one_turn(&[0x60_0188, 0x60_0100, 0x60_0100], &[0]);
    chip.put(0, &[0x7F_FFFF]);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [0x7F_FFFF]);
}

#[test]
fn unknown_sums_are_a_fault() {
    let mut chip = one_turn(&[0x60_0845, 0x60_0100], &[0, 2]);
    let fault = field("the sums of the elements", SUMS, 0x60_0845);
    assert_eq!(chip.run_configuration(), fault);
    chip.set(SUMS, 0x60_0844);
    chip.set(SUMS + 4, 0x60_0101);
    let fault = field("the sums of the elements", SUMS + 4, 0x60_0101);
    assert_eq!(chip.run_configuration(), fault);
}

#[test]
fn a_negated_product_has_the_other_sign() {
    let mut chip = one_turn(&[], &[0]);
    chip.set(0, 0x0220_8C00);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [-1]);
}

/// A program uses it for an element that has no output.
#[test]
fn an_element_can_do_nothing() {
    let mut chip = one_turn(&[], &[1]);
    chip.set(0, 0x0200_0000);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x840), [10]);
    chip.select_other();
    chip.set(OUTPUT, 0x8006_0040);
    let what = "an output of an element without an operation";
    assert_eq!(chip.run_configuration(), unsupported(what, 0));
}

#[test]
fn an_input_can_go_backward() {
    let mut chip = Chip::new();
    chip.put(0x20, &[1, 2, 3, 4]);
    chip.configure(&elements(0x8000));
    chip.set(BACK, 0x8400_0000);
    chip.set(BACK + 4, 0x0001_0003);
    chip.set(BACK + 16, 0x1002_0020);
    chip.set(BACK + 20, 0x0023_0000);
    chip.set(OUTPUT, 0x8406_0040);
    chip.set(OUTPUT + 4, 0x0001_0003);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [4, 3, 2, 1, 0]);
}

#[test]
fn an_output_can_reverse_the_bits_of_its_index() {
    let mut chip = Chip::new();
    chip.put(0, &[1, 2, 3, 4]);
    chip.configure(&elements(0x8000));
    chip.set(BACK, 0x8400_0000);
    chip.set(BACK + 4, 0x0001_0003);
    chip.set(OUTPUT, 0x8406_0101);
    chip.set(OUTPUT + 4, 0x0001_0003);
    chip.set(OUTPUT + 20, 0x2003_0006);
    chip.run_configuration().unwrap();
    for (offset, value) in [(0, 1), (32, 2), (16, 3), (48, 4)] {
        assert_eq!(chip.words(0x101 + offset), [value]);
    }

    // The index has only 6 bits.
    chip.select_other();
    chip.set(BACK + 4, 0x0001_0040);
    chip.set(OUTPUT + 4, 0x0001_0040);
    let fault = field("the order of the addresses", OUTPUT + 20, 0x2003_0006);
    assert_eq!(chip.run_configuration(), fault);
}

/// The configuration of a Fourier transform with 64 complex values.
fn transform() -> Chip {
    let mut chip = Chip::new();
    let mut words = vec![
        (0, 0x02A0_0C56),
        (4, 0x13A0_0C56),
        (8, 0x22A0_0C56),
        (12, 0x33A0_0C56),
        (SUMS, 0x2060_0155),
        (SUMS + 4, 0x2060_0100),
        (SUMS + 8, 0x3060_0450),
    ];
    words.extend([0, 4, 8].map(|offset| (FRONT_MAP + offset, 0x3210)));
    for buffer in 0..4 {
        let first = FRONT + 72 * buffer;
        let half = (buffer & 1) << 16;
        let modes = [0x8001_0300, 0x8000_0100 | half, 0x8008_0100 | half];
        for (generator, mode) in (first..).step_by(24).zip(modes) {
            let last = [mode, 0x03FF_0000, 0x0001_0005, 0x0001_4000, 0x0002_0000];
            words.extend((generator..).step_by(4).zip(last));
            words.push((generator + 20, 0x8003_0000));
        }
    }
    chip.configure(&words);
    for turn in 0..32_u32 {
        let angle = std::f64::consts::TAU * f64::from(turn) / 64.0;
        let [cos, sin] = [angle.cos(), angle.sin()].map(|x| (x * f64::from(ONE)).round() as i32);
        for (buffer, value) in [(0, cos), (1, -sin), (2, -sin), (3, cos)] {
            chip.put(TABLES + 0x800 * buffer + 0x300 + turn, &[value]);
        }
    }
    chip
}

/// The input has the order of the reversed bits, with the even addresses in the buffers 0 and 2.
fn set_input(chip: &mut Chip, index: u32, (real, imaginary): (i32, i32)) {
    let address = index.reverse_bits() >> 26;
    let half = address & 1;
    chip.put(0x800 * half + 0x100 + address, &[real]);
    chip.put(0x800 * (half + 2) + 0x100 + address, &[imaginary]);
}

#[test]
fn six_stages_make_a_fourier_transform() {
    for (input, amplitude) in [(0, 1000), (1, 4000), (13, -3000), (63, 2500)] {
        let mut chip = transform();
        for index in 0..64 {
            set_input(&mut chip, index, (0, 0));
        }
        set_input(&mut chip, input, (amplitude, 0));
        chip.run_configuration().unwrap();
        for output in 0..64 {
            let half = output & 1;
            let real: [i32; 1] = chip.words(0x800 * half + 0x100 + output);
            let imaginary: [i32; 1] = chip.words(0x800 * (half + 2) + 0x100 + output);
            let angle = -std::f64::consts::TAU * f64::from(input * output) / 64.0;
            for (value, part) in [(real[0], angle.cos()), (imaginary[0], angle.sin())] {
                let expected = f64::from(amplitude) * part;
                assert!(
                    (f64::from(value) - expected).abs() < 4.0,
                    "{input} {output}"
                );
            }
        }
    }
}

/// We do not know where the VME keeps the other half of its values.
#[test]
fn a_transform_makes_the_other_words_unknown() {
    let mut chip = transform();
    chip.run_configuration().unwrap();
    let mut view = chip.engine.view(&mut chip.bus);
    let at = PhysAddr(0x0400_0000 + 4 * 0x101);
    assert!(view.read32(at).is_err());
}

/// The values and the factors must stay in their buffers.
#[test]
fn a_transform_after_the_end_of_a_buffer_is_a_fault() {
    for (kinds, start) in [(vec![FRONT], 0x7E1), (vec![BACK, OUTPUT], 0x7C1)] {
        let mut chip = transform();
        for buffer in 0..4 {
            for kind in &kinds {
                let offset = kind + 72 * buffer;
                let mode = chip.read(0x040F_8000 + offset) & !0x7FF;
                chip.set(offset, mode | start);
            }
        }
        let value = chip.read(0x040F_8000 + kinds[0]);
        let fault = field("the first address of a transform", kinds[0], value);
        assert_eq!(chip.run_configuration(), fault);
    }
}

#[test]
fn an_unknown_transform_is_a_fault() {
    for (offset, value, what) in [
        (0, 0x0220_0C56, "an element of a transform"),
        (4, 0x13A0_8C56, "an element of a transform"),
        (FRONT + 8, 0x0001_0004, "a generator of a transform"),
        (BACK + 72, 0x8000_0100, "a generator of a transform"),
        (OUTPUT + 20, 0x0003_0000, "a generator of a transform"),
        (0x74, 0x3010, "a map of a transform"),
    ] {
        let mut chip = transform();
        chip.set(offset, value);
        assert_eq!(chip.run_configuration(), field(what, offset, value));
    }
}
