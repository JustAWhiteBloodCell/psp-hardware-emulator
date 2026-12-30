//! See docs/hardware/i2c.md#audio-codec

use psp_core::{
    clock_generator::ClockGenerator, device::Device, i2c::I2c, memory::Memory,
    saved_state::StateFile,
};

const CODEC_WRITE: u32 = 0x34;
const WRITE_AND_STOP: u32 = 0x87;

/// Output 2 and the two converters, as 1.50 writes it.
const OUTPUTS: (u32, u32) = (26, 0x19A);
const NO_MUTE: (u32, u32) = (5, 0);
/// Each converter goes to the mixer of its side.
const PATHS: [(u32, u32); 2] = [(34, 0x150), (37, 0x150)];

struct Bench(I2c, Memory);

impl Bench {
    fn new() -> Self {
        let clock = ClockGenerator::new([8, 0, 0]);
        Self(I2c::new(clock), Memory::new([0; 0x1000]))
    }

    fn started() -> Self {
        let mut bench = Self::new();
        bench.send(&PATHS);
        bench.send(&[NO_MUTE, OUTPUTS, (40, 0x0EE), (41, 0x1EE)]);
        bench
    }

    fn send(&mut self, writes: &[(u32, u32)]) {
        for (register, value) in writes {
            for (offset, value) in [
                (0x08, 2),
                (0x0C, CODEC_WRITE),
                (0x0C, register << 1 | value >> 8),
                (0x0C, value & 0xFF),
                (0x04, WRITE_AND_STOP),
            ] {
                self.0.write(offset, value, &mut self.1).unwrap();
            }
        }
    }

    fn warnings(&self) -> Vec<(String, u32)> {
        let warnings = self.0.warnings().into_iter();
        warnings.map(|w| (w.what.into_owned(), w.value)).collect()
    }
}

#[test]
fn the_levels_are_the_low_7_bits() {
    let bench = Bench::started();
    assert_eq!(bench.0.sound_levels(), [Some(0x6E); 2]);
}

/// Without bit 8, the chip only keeps the value for the next change.
#[test]
fn bit_8_changes_the_two_sides_together() {
    let mut bench = Bench::started();
    bench.send(&[(40, 0x0F0)]);
    assert_eq!(bench.0.sound_levels(), [Some(0x6E); 2]);
    bench.send(&[(41, 0x172)]);
    assert_eq!(bench.0.sound_levels(), [Some(0x70), Some(0x72)]);
    bench.send(&[(41, 0x074), (40, 0x176)]);
    assert_eq!(bench.0.sound_levels(), [Some(0x76), Some(0x74)]);
}

#[test]
fn a_level_below_0x30_is_silent() {
    let mut bench = Bench::started();
    bench.send(&[(40, 0x02F), (41, 0x130)]);
    assert_eq!(bench.0.sound_levels(), [None, Some(0x30)]);
    bench.send(&[(40, 0x080), (41, 0x180)]);
    assert_eq!(bench.0.sound_levels(), [None; 2]);
}

#[test]
fn the_soft_mute_keeps_the_levels() {
    let mut bench = Bench::started();
    bench.send(&[(5, 8)]);
    assert_eq!(bench.0.sound_levels(), [None; 2]);
    bench.send(&[NO_MUTE]);
    assert_eq!(bench.0.sound_levels(), [Some(0x6E); 2]);
}

/// Bits 8 and 7 are the converters, and bits 4 and 3 are the buffers of output 2.
#[test]
fn a_side_needs_its_converter_and_its_output() {
    let mut bench = Bench::started();
    for (bit, left, right) in [
        (8, None, Some(0x6E)),
        (7, Some(0x6E), None),
        (4, None, Some(0x6E)),
        (3, Some(0x6E), None),
        (1, Some(0x6E), Some(0x6E)),
    ] {
        bench.send(&[(26, OUTPUTS.1 & !(1 << bit))]);
        assert_eq!(bench.0.sound_levels(), [left, right], "bit {bit}");
    }
}

#[test]
fn a_reset_gives_the_values_of_the_data_sheet() {
    assert_eq!(Bench::new().0.sound_levels(), [None; 2]);
    let mut bench = Bench::started();
    bench.send(&[(15, 1)]);
    assert_eq!(bench.0.sound_levels(), [None; 2]);
    bench.send(&[OUTPUTS]);
    bench.send(&PATHS);
    assert_eq!(bench.0.sound_levels(), [None; 2], "the soft mute is on");
    bench.send(&[NO_MUTE]);
    assert_eq!(bench.0.sound_levels(), [Some(0x79); 2]);
}

#[test]
fn a_side_needs_the_way_to_its_mixer() {
    let mut bench = Bench::started();
    bench.send(&[(34, 0x050)]);
    assert_eq!(bench.0.sound_levels(), [None, Some(0x6E)]);
    bench.send(&[PATHS[0], (37, 0x050)]);
    assert_eq!(bench.0.sound_levels(), [Some(0x6E), None]);
}

/// The host does not do this work, so the user must see it.
#[test]
fn a_setting_that_changes_the_sound_in_a_different_way_gives_a_warning() {
    let mut bench = Bench::started();
    for (register, normal, other) in [
        (5, 0x000, 0x002),
        (7, 0x002, 0x022),
        (10, 0x0FF, 0x0FE),
        (11, 0x1FF, 0x1FE),
        (12, 0x00F, 0x007),
        (13, 0x00F, 0x007),
        (16, 0x000, 0x001),
        (23, 0x0C0, 0x0D0),
        (24, 0x000, 0x010),
        (26, 0x19A, 0x1FA),
        (34, 0x150, 0x1D0),
        (35, 0x050, 0x150),
        (36, 0x050, 0x150),
        (37, 0x150, 0x1D0),
    ] {
        let old = bench.warnings();
        bench.send(&[(register, normal)]);
        assert_eq!(bench.warnings(), old, "register {register}");
        bench.send(&[(register, other)]);
        let new = &bench.warnings()[old.len()..];
        assert!(matches!(new, [(_, value)] if *value == other), "{new:?}");
    }
}

/// Some drivers write their registers for a newer chip also to this one.
#[test]
fn the_registers_of_a_newer_chip_have_no_effect() {
    let mut bench = Bench::started();
    let writes: Vec<_> = (43..=55).map(|register| (register, 0x1FF)).collect();
    bench.send(&writes);
    assert_eq!(bench.0.sound_levels(), [Some(0x6E); 2]);
    assert_eq!(
        bench.warnings(),
        [("ignored a register after".into(), 42)],
        "one line for all of them"
    );
}

/// We know no driver that uses it.
#[test]
#[should_panic(expected = "the register")]
fn register_56_is_a_fault() {
    Bench::new().send(&[(56, 0)]);
}

#[test]
fn a_state_between_the_two_sides_continues() {
    let mut bench = Bench::started();
    bench.send(&[(40, 0x0F0)]);
    let mut file = StateFile::save();
    bench.0.state(&mut file).unwrap();
    let bytes = file.into_bytes().unwrap();
    let mut loaded = Bench::new();
    let mut file = StateFile::load(&bytes).unwrap();
    loaded.0.state(&mut file).unwrap();
    file.end().unwrap();
    assert_eq!(loaded.0.sound_levels(), [Some(0x6E); 2]);
    loaded.send(&[(41, 0x1F1)]);
    assert_eq!(loaded.0.sound_levels(), [Some(0x70), Some(0x71)]);
}
