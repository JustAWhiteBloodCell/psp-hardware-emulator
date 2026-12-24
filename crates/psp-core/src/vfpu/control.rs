//! The control registers. See docs/hardware/vfpu.md#control-registers.

use super::{
    Unknown,
    prefix::{Destination, Prefixes, Source},
    random,
};
use crate::saved_state::{Section, StateError, Value};

/// The numbers without bit 7. Thus 0 is the register 128 of the assembler.
pub mod number {
    pub const PREFIX_S: u32 = 0;
    pub const PREFIX_T: u32 = 1;
    pub const PREFIX_D: u32 = 2;
    pub const CONDITION: u32 = 3;
    pub const RESERVED: u32 = 4;
    pub const REVISION: u32 = 7;
    pub const FIRST_RANDOM: u32 = 8;
    pub const LAST_RANDOM: u32 = 15;
}

const REVISION: u32 = 0x7772_CEAB;
const CONDITION_BITS: u32 = 0x3F;
const RANDOM_BITS: u32 = 0x000F_FFFF;
const RANDOM_EXPONENT: u32 = 0x3F80_0000;

pub struct Control {
    pub prefixes: Prefixes,
    condition: u32,
    pub random: random::Registers,
}

/// The prefixes have no effect. The other values are those that the kernel gives to a new thread.
impl Default for Control {
    fn default() -> Self {
        Self {
            prefixes: Prefixes::default(),
            condition: CONDITION_BITS,
            random: [1, 2, 4, 8, 0, 0, 0, 0].map(|state| RANDOM_EXPONENT | state),
        }
    }
}

impl Control {
    pub fn read(&self, number: u32) -> u32 {
        match number {
            number::PREFIX_S => self.prefixes.s.bits(),
            number::PREFIX_T => self.prefixes.t.bits(),
            number::PREFIX_D => self.prefixes.d.bits(),
            number::CONDITION => self.condition,
            number::REVISION => REVISION,
            number::FIRST_RANDOM..=number::LAST_RANDOM => {
                self.random[(number - number::FIRST_RANDOM) as usize]
            }
            _ => 0,
        }
    }

    /// Bits 0 to 3 belong to the lanes. Bit 4 is 1 if a lane is 1, and bit 5 if all lanes are 1.
    pub fn condition(&self, bit: u32) -> bool {
        self.condition >> bit & 1 != 0
    }

    /// Changes only the bits in `mask`.
    pub fn set_conditions(&mut self, mask: u32, bits: u32) {
        self.condition = self.condition & !mask | bits & mask;
    }

    pub fn write(&mut self, number: u32, value: u32) -> Result<(), Unknown> {
        match number {
            number::PREFIX_S => self.prefixes.s = Source::new(value),
            number::PREFIX_T => self.prefixes.t = Source::new(value),
            number::PREFIX_D => self.prefixes.d = Destination::new(value),
            number::CONDITION => self.condition = value & CONDITION_BITS,
            number::RESERVED if value == 0 => {}
            number::FIRST_RANDOM..=number::LAST_RANDOM => {
                let state = value & RANDOM_BITS | RANDOM_EXPONENT;
                self.random[(number - number::FIRST_RANDOM) as usize] = state;
            }
            _ => return Err(Unknown),
        }
        Ok(())
    }
}

impl Value for Control {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            prefixes,
            condition,
            random,
        } = self;
        section.value(prefixes)?;
        section.value(condition)?;
        section.check(*condition & !CONDITION_BITS == 0, "the VFPU conditions")?;
        section.value(random)?;
        let is_correct = |state: &u32| state & !RANDOM_BITS == RANDOM_EXPONENT;
        section.check(random.iter().all(is_correct), "the VFPU random numbers")
    }
}
