//! See docs/formats/saved-state.md

use super::{Cpu, control::Control};
use crate::{
    address::VirtAddr,
    saved_state::{Section, StateError, Value},
};

impl Cpu {
    pub fn state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // The construction of the machine gives it.
            processor: _,
            registers,
            pc,
            slot,
            linked,
            halted,
            cop0,
            fpu,
            vfpu,
            // The Media Engine saves it.
            video_unit: _,
            // Machine code is not state of the console.
            translator: _,
        } = self;
        section.value(registers)?;
        section.value(pc)?;
        section.value(slot)?;
        section.value(linked)?;
        section.value(halted)?;
        section.value(cop0)?;
        section.value(fpu)?;
        section.value(vfpu)
    }
}

impl Value for Control {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let (mut number, mut target) = match *self {
            Self::Next => (0, VirtAddr(0)),
            Self::NotTaken => (1, VirtAddr(0)),
            Self::Skip => (2, VirtAddr(0)),
            Self::Branch(target) => (3, target),
            Self::Jump(target) => (4, target),
            Self::Return(target) => (5, target),
        };
        section.value::<u8>(&mut number)?;
        section.value(&mut target)?;
        let has_target = (3..=5).contains(&number);
        section.check(has_target || target.0 == 0, "a target without a branch")?;
        *self = match number {
            0 => Self::Next,
            1 => Self::NotTaken,
            2 => Self::Skip,
            3 => Self::Branch(target),
            4 => Self::Jump(target),
            5 => Self::Return(target),
            _ => return section.check(false, "the delay slot"),
        };
        Ok(())
    }
}
