use crate::saved_state::{Section, StateError, Value};
use std::mem::offset_of;

/// The 32 general registers, and the result registers of the multiplier.
#[derive(Default)]
#[repr(C)]
pub struct Registers {
    general: [u32; 32],
    pub hi: u32,
    pub lo: u32,
}

impl Registers {
    /// Machine code uses the registers as words: the 32 general ones, `hi` and `lo`.
    pub const HI: usize = offset_of!(Self, hi) / 4;
    pub const LO: usize = offset_of!(Self, lo) / 4;
    pub const WORDS: usize = size_of::<Self>() / 4;

    pub fn get(&self, number: usize) -> u32 {
        self.general[number]
    }

    pub fn set(&mut self, number: usize, value: u32) {
        if number != 0 {
            self.general[number] = value;
        }
    }
}

impl Value for Registers {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { general, hi, lo } = self;
        section.value(general)?;
        section.check(general[0] == 0, "register 0 of the CPU")?;
        section.value(hi)?;
        section.value(lo)
    }
}
