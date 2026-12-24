use super::{Cpu, Exception, Instruction, control::Control, names::opcode, stop::Trap};
use crate::{
    address::{PhysAddr, VirtAddr},
    bus::Bus,
};

impl Cpu {
    /// Loads and stores.
    pub(super) fn access_data(
        &mut self,
        instruction: Instruction,
        bus: &mut Bus,
    ) -> Result<Control, Trap> {
        let offset = instruction.signed_immediate();
        let at = VirtAddr(self.rs(instruction).wrapping_add(offset));
        match instruction.opcode() {
            opcode::LB..=opcode::LWR | opcode::LL => self.load(instruction, at, bus)?,
            opcode::SB..=opcode::SW | opcode::SWR => self.store(instruction, at, bus)?,
            opcode::SC => self.store_linked(instruction, at, bus)?,
            _ => return Err(Trap::unknown(instruction)),
        }
        Ok(Control::Next)
    }

    fn load(&mut self, instruction: Instruction, at: VirtAddr, bus: &mut Bus) -> Result<(), Trap> {
        let old = self.rt(instruction);
        let value = match instruction.opcode() {
            opcode::LB => bus.read8(self.translate(at)?)? as i8 as u32,
            opcode::LH => bus.read16(self.load_address(at, 2)?)? as i16 as u32,
            opcode::LWL => load_left(old, bus.read32(self.word_of(at)?)?, bit_offset(at)),
            opcode::LBU => bus.read8(self.translate(at)?)?.into(),
            opcode::LHU => bus.read16(self.load_address(at, 2)?)?.into(),
            opcode::LWR => load_right(old, bus.read32(self.word_of(at)?)?, bit_offset(at)),
            opcode::LW | opcode::LL => bus.read32(self.load_address(at, 4)?)?,
            _ => return Err(Trap::unknown(instruction)),
        };
        self.linked |= instruction.opcode() == opcode::LL;
        self.registers.set(instruction.rt(), value);
        Ok(())
    }

    fn store(&mut self, instruction: Instruction, at: VirtAddr, bus: &mut Bus) -> Result<(), Trap> {
        let value = self.rt(instruction);
        match instruction.opcode() {
            opcode::SB => bus.write8(self.translate(at)?, value as u8)?,
            opcode::SH => bus.write16(self.store_address(at, 2)?, value as u16)?,
            opcode::SW => bus.write32(self.store_address(at, 4)?, value)?,
            part => {
                let word = self.word_of(at)?;
                let store_part = if part == opcode::SWL {
                    store_left
                } else {
                    store_right
                };
                let merged = store_part(bus.read32(word)?, value, bit_offset(at));
                bus.write32(word, merged)?;
            }
        }
        Ok(())
    }

    fn store_linked(
        &mut self,
        instruction: Instruction,
        at: VirtAddr,
        bus: &mut Bus,
    ) -> Result<(), Trap> {
        let word = self.store_address(at, 4)?;
        if self.linked {
            bus.write32(word, self.rt(instruction))?;
        }
        self.registers.set(instruction.rt(), self.linked.into());
        self.linked = false;
        Ok(())
    }

    fn load_address(&self, at: VirtAddr, size: u32) -> Result<PhysAddr, Trap> {
        if !at.0.is_multiple_of(size) {
            return Err(Exception::AddressLoad(at).into());
        }
        self.translate(at)
    }

    fn store_address(&self, at: VirtAddr, size: u32) -> Result<PhysAddr, Trap> {
        if !at.0.is_multiple_of(size) {
            return Err(Exception::AddressStore(at).into());
        }
        self.translate(at)
    }

    /// `lwl`, `lwr`, `swl` and `swr` use the word that contains the address.
    fn word_of(&self, at: VirtAddr) -> Result<PhysAddr, Trap> {
        self.translate(VirtAddr(at.0 & !3))
    }
}

fn bit_offset(at: VirtAddr) -> u32 {
    (at.0 & 3) * 8
}

fn load_left(register: u32, word: u32, offset: u32) -> u32 {
    register & (0x00FF_FFFF >> offset) | word << (24 - offset)
}

fn load_right(register: u32, word: u32, offset: u32) -> u32 {
    register & (0xFFFF_FF00 << (24 - offset)) | word >> offset
}

fn store_left(word: u32, register: u32, offset: u32) -> u32 {
    word & (0xFFFF_FF00 << offset) | register >> (24 - offset)
}

fn store_right(word: u32, register: u32, offset: u32) -> u32 {
    word & (0x00FF_FFFF >> (24 - offset)) | register << offset
}
