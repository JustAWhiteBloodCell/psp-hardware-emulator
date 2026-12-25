//! The runs that make sine waves and add them. See docs/hardware/vme.md#sine-waves

use super::{
    Chip,
    run::{BACK, FRONT, OUTPUT, TABLES, elements, field, unsupported},
};

const SUMS: u32 = 0x60;
const ONE: i32 = 1 << 21;
const COUNT: usize = 62;
/// The elements 1 and 3 do nothing.
const OSCILLATORS: [(u32, u32); 7] = [
    (0x00, 0x0324_0C55),
    (0x04, 0x1200_0000),
    (0x08, 0x03A4_0C55),
    (0x0C, 0x3200_0000),
    (SUMS, 0x80BB),
    (SUMS + 4, 0x8000),
    (SUMS + 8, 0x2000),
];

impl Chip {
    fn set_generator(&mut self, generator: u32, words: [u32; 5]) {
        for (offset, word) in (generator..).step_by(4).zip(words) {
            self.set(offset, word);
        }
    }
}

/// Each result is 2 * cos * the last value - the value before it.
fn oscillators() -> Chip {
    let mut chip = Chip::new();
    chip.configure(&OSCILLATORS);
    chip.set(0x74, 0x2210);
    chip.set(0x78, 0x2200);
    let results = [0x0001_0007, 0x0001_803D, 0xC000, 0x0002_0000];
    let [inner, middle, outer, format] = results;
    chip.set_generator(FRONT, [0x8400_0010, inner, middle, outer, format]);
    let back = [0x8300_0100, 0x0001_0003, 0x0001_8001, 0x0001_C03D];
    chip.set_generator(
        BACK + 144,
        [back[0], back[1], back[2], back[3], 0x0602_0000],
    );
    chip.set_generator(OUTPUT, [0x8207_0102, inner, middle, outer, format]);
    chip.set_generator(OUTPUT + 144, [0x8204_0102, inner, middle, outer, format]);
    chip
}

fn sine(turn: u32, start: f64) -> i32 {
    (1e6 * (start + 0.1 * f64::from(turn)).sin()).round() as i32
}

#[test]
fn two_oscillators_make_sine_waves() {
    let mut chip = oscillators();
    let factor = (0.1_f64.cos() * f64::from(1 << 22)).round() as i32;
    chip.put(TABLES + 0x10, &[-(1 << 21), 0, 0, 0, factor, 0, 0, 0]);
    let starts = [(2, 0.3), (3, 0.35)];
    for (buffer, start) in starts {
        let first = [sine(0, start), sine(1, start)];
        chip.put(0x800 * buffer + 0x100, &first);
    }
    chip.run_configuration().unwrap();
    for (buffer, start) in starts {
        let values: [i32; COUNT] = chip.words(0x800 * buffer + 0x102);
        for (turn, value) in (0..).zip(values) {
            let expected = sine(turn + 2, start);
            assert!((value - expected).abs() < 200, "{turn} {value} {expected}");
        }
        let copy: [i32; COUNT] = chip.words(0x800 * (buffer - 2) + 0x102);
        assert_eq!(copy, values);
    }
}

/// The program waits at least 5 turns before it reads a result.
#[test]
fn an_early_read_of_a_result_is_a_fault() {
    let mut chip = Chip::new();
    chip.configure(&elements(0x8000));
    for (distance, expected) in [
        (4, unsupported("an early read after a write of the word", 4)),
        (5, Ok(())),
    ] {
        chip.set(BACK, 0x8400_0000);
        chip.set(BACK + 4, 0x0001_0007);
        chip.set(OUTPUT, 0x8406_0000 | distance);
        chip.set(OUTPUT + 4, 0x0001_0007);
        assert_eq!(chip.run_configuration(), expected);
    }
}

/// The buffers 0 to 3 have 1, 10, 100 and 1000, and the front buffers 2 and 3 have 2 and 1.
#[test]
fn a_wave_is_added_with_its_factor() {
    for (words, first, expected) in [
        (
            [
                0x3220_0C55,
                0x2320_0C55,
                0x32A0_0C55,
                0x23A0_0C55,
                0x60_0170,
                0x60_0100,
            ],
            0,
            [201, 2010],
        ),
        (
            [
                0x2320_0C55,
                0x3220_0C55,
                0x23A0_0C55,
                0x32A0_0C55,
                0x60_0109,
                0x60_0800,
            ],
            2,
            [201, 2010],
        ),
    ] {
        let mut chip = Chip::new();
        for (buffer, value) in [(0, 1), (1, 10), (2, 100), (3, 1000)] {
            chip.put(0x800 * buffer, &[value]);
        }
        chip.put(TABLES + 0x1000, &[2 * ONE]);
        chip.put(TABLES + 0x1800, &[ONE]);
        chip.configure(&[]);
        for (offset, word) in [0, 4, 8, 12, SUMS, SUMS + 4].into_iter().zip(words) {
            chip.set(offset, word);
        }
        chip.set(SUMS + 8, 0x60_2000);
        for map in [0x70, 0x78] {
            chip.set(map, 0x3210);
        }
        for buffer in [2, 3] {
            chip.set(FRONT + 72 * buffer, 0x8000_0000);
        }
        chip.set(BACK, 0x8000_0000);
        let data = if first == 0 { [6, 7] } else { [7, 6] };
        for (buffer, data) in (first..).zip(data) {
            chip.set(OUTPUT + 72 * buffer, 0x8000_0040 | data << 16);
        }
        chip.run_configuration().unwrap();
        let results = [first, first + 1].map(|buffer| chip.words::<1>(0x800 * buffer + 0x40)[0]);
        assert_eq!(results, expected);
        // The other two buffers have no sum.
        chip.select_other();
        chip.set(OUTPUT + 72 * (3 - first), 0x8006_0040);
        let offset = OUTPUT + 72 * (3 - first);
        let fault = field("the data of a generator", offset, 0x8006_0040);
        assert_eq!(chip.run_configuration(), fault);
    }
}

/// The program switches a generator off with bit 31 and keeps its other words.
#[test]
fn a_generator_can_be_off() {
    let mut chip = Chip::new();
    chip.put(0, &[7]);
    chip.configure(&elements(0x8000));
    chip.set(FRONT, 0x0400_0000);
    chip.set(FRONT + 4, 0x0001_001F);
    chip.set(BACK, 0x8000_0000);
    chip.set(OUTPUT, 0x8006_0040);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [7]);
}
