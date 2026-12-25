//! The instructions for the video unit. See docs/hardware/media-engine.md#video-registers.

use super::{Cpu, Instruction, control::Control, names::opcode, stop::Trap};
use crate::{access::Access, processor::Processor};

/// The field of the base register always has this number.
const BASE: usize = 7;

impl Cpu {
    pub(super) fn video(
        &mut self,
        instruction: Instruction,
        bus: &mut impl Access,
    ) -> Result<Control, Trap> {
        if self.processor != Processor::MediaEngine || instruction.rs() != BASE {
            return Err(Trap::unknown(instruction));
        }
        let number = instruction.immediate();
        if instruction.opcode() == opcode::MTVME {
            let value = self.rt(instruction);
            self.video_unit.write(number, value, bus)?;
        } else {
            let value = self.video_unit.read(number)?;
            self.registers.set(instruction.rt(), value);
        }
        Ok(Control::Next)
    }
}
