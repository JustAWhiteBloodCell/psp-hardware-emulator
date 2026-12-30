//! Runs with loops that differ between the inputs and the outputs.
//! See docs/hardware/vme.md#address-generators

use super::{
    Chip,
    run::{BACK, FRONT, OUTPUT, TABLES, elements, field},
};

const SUM: u32 = 0x0024_0C00;

impl Chip {
    /// Writes the mode, the three loops and the format of a generator.
    fn generate(&mut self, generator: u32, words: [u32; 5]) {
        for (offset, word) in (generator..).step_by(4).zip(words) {
            self.set(offset, word);
        }
    }
}

/// Copies 8 words with the back input in 3 loops of 2 turns, and the steps 1, 2 and 4.
fn copy_with(format: u32) -> [i32; 8] {
    let mut chip = Chip::new();
    chip.put(0, &[0, 1, 2, 3, 4, 5, 6, 7]);
    chip.configure(&elements(0x8000));
    let loops = [0x8700_0000, 0x0001_0001, 0x0002_8002, 0x0004_C004, format];
    chip.generate(BACK, loops);
    let output = [0x8406_0040, 0x0001_0007, 0x8000, 0xC000, 0x0002_0000];
    chip.generate(OUTPUT, output);
    chip.run_configuration().unwrap();
    chip.words(0x40)
}

#[test]
fn each_loop_can_go_backward() {
    assert_eq!(copy_with(0x0002_0000), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(copy_with(0x1002_0000), [1, 0, 3, 2, 5, 4, 7, 6]);
    assert_eq!(copy_with(0x2002_0000), [2, 3, 0, 1, 6, 7, 4, 5]);
    assert_eq!(copy_with(0x4002_0000), [4, 5, 6, 7, 0, 1, 2, 3]);
    assert_eq!(copy_with(0x7002_0000), [7, 6, 5, 4, 3, 2, 1, 0]);
}

/// The front input has one loop, and the back input has two.
#[test]
fn a_sum_can_go_over_two_loops() {
    let mut chip = Chip::new();
    chip.put(0, &[1, 2, 3, 4, 5, 6, 7, 8]);
    chip.put(TABLES, &[1, 10, 100, 1000]);
    chip.configure(&elements(SUM));
    let front = [0x8400_0000, 0x0001_0003, 0x0001_8001, 0xC000, 0x0002_0000];
    let back = [0x8700_0000, 0x0001_0001, 0x0002_8002, 0x0004_C004];
    chip.generate(FRONT, front);
    chip.generate(BACK, [back[0], back[1], back[2], back[3], 0x0602_0000]);
    let output = [0x8206_0040, 0x0001_0003, 0x0001_8001, 0xC000, 0x0002_0000];
    chip.generate(OUTPUT, output);
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x40), [4321, 8765, 0]);
}

#[test]
fn a_result_can_have_16_bits() {
    for (value, expected) in [(0x7FFF, 0x7FFF), (0x8000, 0x7FFF), (-0x8001, -0x8000)] {
        let mut chip = Chip::new();
        chip.put(0, &[value]);
        chip.configure(&elements(0x8800));
        chip.set(BACK, 0x8000_0000);
        chip.set(OUTPUT, 0x8006_0040);
        chip.run_configuration().unwrap();
        assert_eq!(chip.words(0x40), [expected]);
    }
}

#[test]
fn an_unknown_end_of_a_sum_is_a_fault() {
    for format in [0x0202_0000, 0x0102_0000, 0x0702_0000] {
        let mut chip = Chip::new();
        chip.configure(&elements(SUM));
        chip.set(BACK, 0x8000_0000);
        chip.set(BACK + 16, format);
        let fault = field("the end of a sum", BACK + 16, format);
        assert_eq!(chip.run_configuration(), fault);
    }
}

/// A configuration can tell more turns than a number of 32 bits.
#[test]
fn too_many_turns_are_a_fault() {
    for (loops, has_limit) in [
        ([0x0001_1FFF, 0x8000, 0xC000], false),
        // The filter bank of the MP3 decoder.
        ([0x0001_001F, 0x0001_800F, 0x0010_C110], false),
        ([0x0001_23FF, 0x8000, 0xC000], false),
        ([0x0001_2400, 0x8000, 0xC000], true),
        ([0x0001_1FFF, 0x0001_8001, 0xC000], true),
        ([0x0001_3FFF, 0x0001_BFFF, 0x0001_FFFF], true),
    ] {
        let mut chip = Chip::new();
        chip.configure(&elements(0x8000));
        // The mode permits no step, so all addresses stay in the buffer.
        chip.generate(
            BACK,
            [0x8000_0000, loops[0], loops[1], loops[2], 0x0002_0000],
        );
        chip.generate(
            OUTPUT,
            [0x8006_0040, loops[0], loops[1], loops[2], 0x0002_0000],
        );
        let expected = if has_limit {
            field("the turns of a generator", BACK + 4, loops[0])
        } else {
            Ok(())
        };
        assert_eq!(chip.run_configuration(), expected);
    }
}

/// The offset is the start, and the address continues at 0 after 255.
/// See docs/hardware/vme.md#ring-of-the-filter-bank
#[test]
fn a_generator_can_read_a_ring() {
    let mut chip = Chip::new();
    chip.put(0xF0, &[1, 2]);
    chip.put(0x10, &[3, 4]);
    chip.put(0x100, &[99; 0x40]);
    chip.configure(&elements(0x8000));
    let loops = [0x0020_0020, 0x0001_8001, 0xC000];
    let ring = 0x0063_0000;
    chip.generate(
        BACK,
        [0x8600_00FF, loops[0], loops[1], loops[2], 0x0002_00F0],
    );
    chip.set(BACK + 20, ring);
    chip.generate(
        OUTPUT,
        [0x8406_0240, 0x0001_0003, 0x8000, 0xC000, 0x0002_0000],
    );
    chip.run_configuration().unwrap();
    assert_eq!(chip.words(0x240), [1, 3, 2, 4]);
    chip.select_other();
    chip.set(BACK, 0x8600_007F);
    let fault = field("the size of a ring", BACK, 0x8600_007F);
    assert_eq!(chip.run_configuration(), fault);
}
