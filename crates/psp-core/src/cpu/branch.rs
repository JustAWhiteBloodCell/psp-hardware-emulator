use super::{
    Cpu, Instruction,
    control::Control,
    names::{function, opcode},
    stop::Trap,
};
use crate::address::VirtAddr;

const LINK_REGISTER: usize = 31;
const LIKELY_OPCODE: u32 = 0x10;
const LIKELY_CODE: usize = 2;
const LINK_CODE: usize = 0x10;

impl Cpu {
    /// The jumps, and the branches that have their own opcode.
    pub(super) fn branch(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        let (rs, rt) = (self.rs(instruction), self.rt(instruction));
        let taken = match instruction.opcode() & !LIKELY_OPCODE {
            opcode::J => return Ok(self.jump(instruction)),
            opcode::JAL => {
                self.registers.set(LINK_REGISTER, self.return_address());
                return Ok(self.jump(instruction));
            }
            opcode::BEQ => rs == rt,
            opcode::BNE => rs != rt,
            opcode::BLEZ => rs as i32 <= 0,
            _ => rs as i32 > 0,
        };
        let is_likely = instruction.opcode() & LIKELY_OPCODE != 0;
        Ok(self.decide(instruction, taken, is_likely))
    }

    /// Opcode 1. The field of `rt` selects the branch.
    pub(super) fn compare_zero(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        let code = instruction.rt();
        if code & !(LINK_CODE | LIKELY_CODE | 1) != 0 {
            return Err(Trap::unknown(instruction));
        }
        let is_negative = (self.rs(instruction) as i32) < 0;
        let taken = is_negative == (code & 1 == 0);
        if code & LINK_CODE != 0 {
            self.registers.set(LINK_REGISTER, self.return_address());
        }
        Ok(self.decide(instruction, taken, code & LIKELY_CODE != 0))
    }

    /// `jr` and `jalr`.
    pub(super) fn jump_to_register(&mut self, instruction: Instruction) -> Control {
        let control = self.register_target(instruction);
        if instruction.function() == function::JALR {
            let link = self.return_address();
            self.registers.set(instruction.rd(), link);
        }
        control
    }

    /// The slot of a likely branch that is not taken. A jump there still jumps.
    pub(super) fn skip(&self, instruction: Instruction) -> Control {
        match (instruction.opcode(), instruction.function()) {
            (opcode::J | opcode::JAL, _) => self.jump(instruction),
            (opcode::SPECIAL, function::JR | function::JALR) => self.register_target(instruction),
            _ => Control::Next,
        }
    }

    pub(super) fn decide(&self, instruction: Instruction, taken: bool, is_likely: bool) -> Control {
        if taken {
            let offset = instruction.signed_immediate() << 2;
            let target = self.pc.0.wrapping_add(4).wrapping_add(offset);
            return Control::Branch(VirtAddr(target));
        }
        if is_likely {
            Control::Skip
        } else {
            Control::NotTaken
        }
    }

    fn jump(&self, instruction: Instruction) -> Control {
        let region = self.pc.0.wrapping_add(4) & 0xF000_0000;
        let target = instruction.0 << 6 >> 4;
        Control::Jump(VirtAddr(region | target))
    }

    fn register_target(&self, instruction: Instruction) -> Control {
        Control::Jump(VirtAddr(self.rs(instruction) & !3))
    }
}
