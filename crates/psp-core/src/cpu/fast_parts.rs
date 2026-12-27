//! `lwl`, `lwr`, `swl` and `swr` for the decoded code. See docs/design.md#decoded-code

use super::{
    Cpu, Instruction,
    control::Control,
    data::{bit_offset, load_left, load_right, store_left, store_right, word_of},
    fast::{FastMemory, physical, stored},
    names::opcode,
};

impl Cpu {
    /// They use the word that contains the address. Gives nothing and changes nothing if `step`
    /// must do the instruction.
    pub(super) fn fast_part(
        &mut self,
        instruction: Instruction,
        memory: &mut impl FastMemory,
        is_kernel: bool,
    ) -> Option<Control> {
        let address = self.data_address(instruction);
        let at = word_of(physical(address, 1, is_kernel)?);
        let word = u32::from_le_bytes(memory.load(at)?);
        let (rt, offset) = (self.rt(instruction), bit_offset(address));
        let loaded = match instruction.opcode() {
            opcode::LWL => load_left(rt, word, offset),
            opcode::LWR => load_right(rt, word, offset),
            opcode::SWL => {
                return stored(memory.store(at, store_left(word, rt, offset).to_le_bytes()));
            }
            _ => return stored(memory.store(at, store_right(word, rt, offset).to_le_bytes())),
        };
        self.registers.set(instruction.rt(), loaded);
        Some(Control::Next)
    }
}
