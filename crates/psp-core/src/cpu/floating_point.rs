//! The connection to the FPU. See docs/hardware/fpu.md.

use super::{Cpu, Exception, Instruction, control::Control, names::opcode, stop::Trap};
use crate::{
    access::Access,
    fpu::{self, Action},
};

pub(super) const FPU: u32 = 1;

impl Cpu {
    /// The FPU instructions, `lwc1` and `swc1`.
    pub(super) fn floating_point(
        &mut self,
        instruction: Instruction,
        bus: &mut impl Access,
    ) -> Result<Control, Trap> {
        if !self.cop0.is_coprocessor_on(FPU) {
            return Err(Exception::Coprocessor(FPU).into());
        }
        let register = instruction.rt();
        match instruction.opcode() {
            opcode::LWC1 => {
                let at = self.load_address(self.data_address(instruction), 4)?;
                self.fpu.set_register(register, bus.read32(at)?);
            }
            opcode::SWC1 => {
                let at = self.store_address(self.data_address(instruction), 4)?;
                bus.write32(at, self.fpu.register(register))?;
            }
            _ => return self.execute_fpu(instruction),
        }
        Ok(Control::Next)
    }

    fn execute_fpu(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        match self.fpu.execute(instruction.0, self.rt(instruction)) {
            Ok(action) => Ok(self.complete(instruction, action)),
            Err(fpu::Stop::Unknown) => Err(Trap::unknown(instruction)),
            Err(fpu::Stop::Exception) => Err(Exception::FloatingPoint.into()),
        }
    }

    /// Does what the FPU or the VFPU asks for.
    pub(super) fn complete(&mut self, instruction: Instruction, action: Action) -> Control {
        match action {
            Action::Continue => Control::Next,
            Action::WriteCpuRegister(value) => {
                self.registers.set(instruction.rt(), value);
                Control::Next
            }
            Action::Branch { taken, likely } => self.decide(instruction, taken, likely),
        }
    }
}
