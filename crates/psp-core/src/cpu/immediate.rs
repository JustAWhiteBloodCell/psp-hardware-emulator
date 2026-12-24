use super::{Cpu, Instruction, control::Control, names::opcode, special::add, stop::Trap};

impl Cpu {
    /// Opcodes `0x08` to `0x0F`.
    pub(super) fn immediate(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        let rs = self.rs(instruction);
        let signed = instruction.signed_immediate();
        let unsigned = instruction.immediate();
        let value = match instruction.opcode() {
            opcode::ADDI => add(rs, signed)?,
            opcode::ADDIU => rs.wrapping_add(signed),
            opcode::SLTI => u32::from((rs as i32) < signed as i32),
            opcode::SLTIU => u32::from(rs < signed),
            opcode::ANDI => rs & unsigned,
            opcode::ORI => rs | unsigned,
            opcode::XORI => rs ^ unsigned,
            _ => unsigned << 16,
        };
        self.registers.set(instruction.rt(), value);
        Ok(Control::Next)
    }
}
