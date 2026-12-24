use super::{
    Cpu, Exception, Instruction,
    control::Control,
    names::{cache, move0, opcode, special2},
    stop::Trap,
};

const ERET: u32 = 0x4200_0018;

impl Cpu {
    /// Opcode `0x10`.
    pub(super) fn system(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        if !self.cop0.is_kernel() && !self.cop0.is_coprocessor_on(0) {
            return Err(Exception::Coprocessor(0).into());
        }
        if instruction.0 == ERET {
            self.linked = false;
            return Ok(Control::Return(self.cop0.leave()));
        }
        let (register, value) = (instruction.rd(), self.rt(instruction));
        let known = match instruction.rs() as u32 {
            move0::MFC0 => self.cop0.read(register).map(|value| {
                self.registers.set(instruction.rt(), value);
            }),
            move0::MTC0 => self.cop0.write(register, value),
            move0::CFC0 => {
                let value = self.cop0.control[register];
                self.registers.set(instruction.rt(), value);
                Some(())
            }
            move0::CTC0 => {
                self.cop0.control[register] = value;
                Some(())
            }
            _ => None,
        };
        known.ok_or(Trap::unknown(instruction))?;
        Ok(Control::Next)
    }

    /// Opcode `0x1C`: `halt` and the interrupt switch.
    pub(super) fn special2(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        match (instruction.function(), instruction.rd()) {
            (special2::HALT, 0) => self.halted = true,
            (special2::MFIC, 0) => {
                let value = self.cop0.interrupt_switch.into();
                self.registers.set(instruction.rt(), value);
            }
            (special2::MTIC, 0) => {
                self.cop0.interrupt_switch = self.rt(instruction) & 1 != 0;
            }
            _ => return Err(Trap::unknown(instruction)),
        }
        Ok(Control::Next)
    }

    /// We have no cache. See docs/hardware/cpu.md#cache
    pub(super) fn cache(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        match instruction.rt() as u32 {
            cache::LOAD_TAG_I0 | cache::LOAD_TAG_I1 | cache::LOAD_TAG_D0 | cache::LOAD_TAG_D1 => {
                self.cop0.tags = [0; 2];
            }
            cache::STORE_TAG_I0
            | cache::STORE_TAG_I1
            | cache::INVALIDATE_I
            | cache::HIT_INVALIDATE_I
            | cache::STORE_TAG_D0
            | cache::STORE_TAG_D1
            | cache::WRITE_BACK_INVALIDATE_D
            | cache::CREATE_DIRTY_D..=cache::HIT_WRITE_BACK_INVALIDATE_D => {}
            _ => return Err(Trap::unknown(instruction)),
        }
        Ok(Control::Next)
    }

    /// The FPU and the VFPU are not emulated yet, but the CPU can turn them off.
    pub(super) fn coprocessor(&self, instruction: Instruction) -> Result<Control, Trap> {
        let number = match instruction.opcode() {
            opcode::COP1 | opcode::LWC1 | opcode::SWC1 => 1,
            _ => 2,
        };
        if self.cop0.is_coprocessor_on(number) {
            return Err(Trap::unknown(instruction));
        }
        Err(Exception::Coprocessor(number).into())
    }
}
