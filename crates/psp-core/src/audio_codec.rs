//! The chip that changes samples to sound. See docs/hardware/i2c.md#audio-codec.

use crate::{
    fault::Fault,
    saved_state::{Section, StateError, Value},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "audio codec";
const REGISTER_COUNT: usize = 43;
/// Registers of a newer chip. The drivers also write them to this chip.
const NEWER_REGISTERS: std::ops::RangeInclusive<usize> = REGISTER_COUNT..=55;
const LARGEST_VALUE: u16 = 0x1FF;

const CONVERTERS: usize = 5;
const RESET: usize = 15;
const POWER: usize = 26;
const MIXERS: [usize; 2] = [34, 37];
/// The volumes of output 2, left and right.
const VOLUMES: [usize; 2] = [40, 41];

const MUTE: u16 = 1 << 3;
/// The converter and the output buffer, left and right.
const SWITCHES: [u16; 2] = [1 << 8 | 1 << 4, 1 << 7 | 1 << 3];
/// The way from the converter to the mixer of its side.
const PATH: u16 = 1 << 8;
/// A volume with this bit changes the two sides.
const UPDATE: u16 = 1 << 8;
const LEVEL: u16 = 0x7F;
const LOWEST_LEVEL: u8 = 0x30;

/// The registers that are not 0 after a reset, and that we use.
const START_VALUES: [(usize, u16); 5] = [
    (CONVERTERS, MUTE),
    (MIXERS[0], 0x50),
    (MIXERS[1], 0x50),
    (VOLUMES[0], 0x79),
    (VOLUMES[1], 0x79),
];

/// Work that we do not do: the register, its bits, their value without this work, and the name.
const OTHER_WORK: [(usize, u16, u16, &str); 14] = [
    (5, 0x086, 0, "ignored the filter or the lower level:"),
    (7, 0x030, 0, "ignored the exchange of the sides:"),
    (10, 0x0FF, 0xFF, "ignored the left digital volume:"),
    (11, 0x0FF, 0xFF, "ignored the right digital volume:"),
    (12, 0x00F, 0x0F, "ignored the bass:"),
    (13, 0x00F, 0x0F, "ignored the treble:"),
    (16, 0x001, 0, "ignored the 3D sound:"),
    (23, 0x032, 0, "ignored the mono sound or the opposite sign:"),
    (
        24,
        0x070,
        0,
        "ignored the headphone switch or the opposite sign:",
    ),
    (26, 0x064, 0, "ignored the start of a different output:"),
    (34, 0x080, 0, "ignored the left input in the left mixer:"),
    (35, 0x180, 0, "ignored the right side in the left mixer:"),
    (36, 0x180, 0, "ignored the left side in the right mixer:"),
    (37, 0x080, 0, "ignored the right input in the right mixer:"),
];

pub(crate) struct AudioCodec {
    /// The last value that a program wrote.
    registers: [u16; REGISTER_COUNT],
    /// The levels in use. A volume without its update bit does not change them.
    levels: [u8; 2],
    warnings: Warnings,
}

impl Default for AudioCodec {
    fn default() -> Self {
        let mut codec = Self {
            registers: [0; REGISTER_COUNT],
            levels: [0; 2],
            warnings: Warnings::new(DEVICE),
        };
        codec.reset();
        codec
    }
}

impl AudioCodec {
    pub(crate) fn write(&mut self, data: &[u8]) -> Result<(), Fault> {
        let &[register_and_bit_8, low] = data else {
            let count = data.len() as u32;
            return Err(unsupported("a write with this number of bytes:", count));
        };
        let register = usize::from(register_and_bit_8 >> 1);
        let value = u16::from_be_bytes([register_and_bit_8 & 1, low]);
        if NEWER_REGISTERS.contains(&register) {
            self.warnings.add("ignored a register after", 42);
            return Ok(());
        }
        let Some(old) = self.registers.get_mut(register) else {
            return Err(unsupported("the register", register as u32));
        };
        *old = value;
        self.warn(register, value);
        if register == RESET {
            self.reset();
        } else if VOLUMES.contains(&register) && value & UPDATE != 0 {
            self.update_levels();
        }
        Ok(())
    }

    /// The level code of each side of output 2, or nothing if the side is silent.
    pub(crate) fn sound_levels(&self) -> [Option<u8>; 2] {
        [0, 1].map(|side| {
            let level = self.levels[side];
            let is_on = self.registers[CONVERTERS] & MUTE == 0
                && self.registers[POWER] & SWITCHES[side] == SWITCHES[side]
                && self.registers[MIXERS[side]] & PATH != 0;
            (is_on && level >= LOWEST_LEVEL).then_some(level)
        })
    }

    pub(crate) fn warnings(&self) -> &[Warning] {
        self.warnings.list()
    }

    fn reset(&mut self) {
        self.registers = [0; REGISTER_COUNT];
        for (register, value) in START_VALUES {
            self.registers[register] = value;
        }
        self.update_levels();
    }

    fn update_levels(&mut self) {
        self.levels = VOLUMES.map(|register| (self.registers[register] & LEVEL) as u8);
    }

    fn warn(&mut self, written: usize, value: u16) {
        for (register, bits, normal, what) in OTHER_WORK {
            if register == written && value & bits != normal {
                self.warnings.add(what, value.into());
            }
        }
    }
}

impl Value for AudioCodec {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            registers,
            levels,
            warnings,
        } = self;
        section.value(registers)?;
        let is_known = registers.iter().all(|value| *value <= LARGEST_VALUE);
        section.check(is_known, "a register of the audio codec")?;
        section.value(levels)?;
        let is_known = levels.iter().all(|level| u16::from(*level) <= LEVEL);
        section.check(is_known, "a level of the audio codec")?;
        section.value(warnings)
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
