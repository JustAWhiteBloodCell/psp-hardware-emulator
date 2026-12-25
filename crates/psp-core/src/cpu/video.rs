//! The instructions for the video unit. See docs/hardware/media-engine.md#video-registers.

use super::{Cpu, Instruction, control::Control, names::opcode, stop::Trap};
use crate::{fault::Fault, processor::Processor};

const DEVICE: &str = "video unit";
/// The field of the base register always has this number.
const BASE: usize = 7;
const RESET: u32 = 0;

impl Cpu {
    /// The unit does no work: we know only its reset.
    pub(super) fn video(&self, instruction: Instruction) -> Result<Control, Trap> {
        if self.processor != Processor::MediaEngine || instruction.rs() != BASE {
            return Err(Trap::unknown(instruction));
        }
        let register = instruction.immediate();
        if instruction.opcode() != opcode::MTVME || register != RESET {
            return Err(unknown_register(register).into());
        }
        match self.rt(instruction) {
            0 | 1 => Ok(Control::Next),
            value => Err(unsupported_reset(value).into()),
        }
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported_reset(value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what: "the reset value",
        value,
    }
}
