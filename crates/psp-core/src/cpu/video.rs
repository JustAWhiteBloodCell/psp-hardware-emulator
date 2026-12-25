//! The instructions for the video unit. See docs/hardware/media-engine.md#video-registers.

use super::{Cpu, Instruction, control::Control, names::opcode, stop::Trap};
use crate::processor::Processor;

/// The field of the base register always has this number.
const BASE: usize = 7;

impl Cpu {
    pub(super) fn video(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        if self.processor != Processor::MediaEngine || instruction.rs() != BASE {
            return Err(Trap::unknown(instruction));
        }
        let number = instruction.immediate();
        if instruction.opcode() == opcode::MTVME {
            self.video_unit.write(number, self.rt(instruction))?;
        } else {
            let value = self.video_unit.read(number)?;
            self.registers.set(instruction.rt(), value);
        }
        Ok(Control::Next)
    }
}
