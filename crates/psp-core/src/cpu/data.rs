use super::{
    Cpu, Exception, Instruction, StopCause, control::Control, names::opcode, segment, stop::Trap,
};
use crate::{
    access::Access,
    address::{PhysAddr, VirtAddr},
};

impl Cpu {
    /// Loads and stores.
    pub(super) fn access_data(
        &mut self,
        instruction: Instruction,
        bus: &mut impl Access,
    ) -> Result<Control, Trap> {
        let at = self.data_address(instruction);
        match instruction.opcode() {
            opcode::LB..=opcode::LWR | opcode::LL => self.load(instruction, at, bus)?,
            opcode::SB..=opcode::SW | opcode::SWR => self.store(instruction, at, bus)?,
            opcode::SC => self.store_linked(instruction, at, bus)?,
            _ => return Err(Trap::unknown(instruction)),
        }
        Ok(Control::Next)
    }

    pub(super) fn data_address(&self, instruction: Instruction) -> VirtAddr {
        let offset = instruction.signed_immediate();
        VirtAddr(self.rs(instruction).wrapping_add(offset))
    }

    fn load(
        &mut self,
        instruction: Instruction,
        at: VirtAddr,
        bus: &mut impl Access,
    ) -> Result<(), Trap> {
        let old = self.rt(instruction);
        let value = match instruction.opcode() {
            opcode::LB => bus.read8(self.load_address(at, 1)?)? as i8 as u32,
            opcode::LH => bus.read16(self.load_address(at, 2)?)? as i16 as u32,
            opcode::LWL => load_left(old, bus.read32(self.load_word_of(at)?)?, bit_offset(at)),
            opcode::LBU => bus.read8(self.load_address(at, 1)?)?.into(),
            opcode::LHU => bus.read16(self.load_address(at, 2)?)?.into(),
            opcode::LWR => load_right(old, bus.read32(self.load_word_of(at)?)?, bit_offset(at)),
            opcode::LW | opcode::LL => bus.read32(self.load_address(at, 4)?)?,
            _ => return Err(Trap::unknown(instruction)),
        };
        self.linked |= instruction.opcode() == opcode::LL;
        self.registers.set(instruction.rt(), value);
        Ok(())
    }

    fn store(
        &mut self,
        instruction: Instruction,
        at: VirtAddr,
        bus: &mut impl Access,
    ) -> Result<(), Trap> {
        let value = self.rt(instruction);
        match instruction.opcode() {
            opcode::SB => bus.write8(self.store_address(at, 1)?, value as u8)?,
            opcode::SH => bus.write16(self.store_address(at, 2)?, value as u16)?,
            opcode::SW => bus.write32(self.store_address(at, 4)?, value)?,
            part => {
                let word = self.store_word_of(at)?;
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
        bus: &mut impl Access,
    ) -> Result<(), Trap> {
        let word = self.store_address(at, 4)?;
        if self.linked {
            bus.write32(word, self.rt(instruction))?;
        }
        self.registers.set(instruction.rt(), self.linked.into());
        self.linked = false;
        Ok(())
    }

    pub(super) fn load_address(&self, at: VirtAddr, size: u32) -> Result<PhysAddr, Trap> {
        self.address(at, size, Exception::AddressLoad(at))
    }

    pub(super) fn store_address(&self, at: VirtAddr, size: u32) -> Result<PhysAddr, Trap> {
        self.address(at, size, Exception::AddressStore(at))
    }

    fn address(&self, at: VirtAddr, size: u32, error: Exception) -> Result<PhysAddr, Trap> {
        let is_permitted = self.cop0.is_kernel() || !segment::is_kernel_only(at);
        if !is_permitted || !at.0.is_multiple_of(size) {
            return Err(error.into());
        }
        segment::translate(at).ok_or(Trap::Stop(StopCause::Segment(at)))
    }

    /// `lwl` and `lwr` use the word that contains the address.
    fn load_word_of(&self, at: VirtAddr) -> Result<PhysAddr, Trap> {
        self.load_address(at, 1).map(word_of)
    }

    fn store_word_of(&self, at: VirtAddr) -> Result<PhysAddr, Trap> {
        self.store_address(at, 1).map(word_of)
    }
}

pub(super) fn word_of(at: PhysAddr) -> PhysAddr {
    PhysAddr(at.0 & !3)
}

pub(super) fn bit_offset(at: VirtAddr) -> u32 {
    (at.0 & 3) * 8
}

pub(super) fn load_left(register: u32, word: u32, offset: u32) -> u32 {
    register & (0x00FF_FFFF >> offset) | word << (24 - offset)
}

pub(super) fn load_right(register: u32, word: u32, offset: u32) -> u32 {
    register & (0xFFFF_FF00 << (24 - offset)) | word >> offset
}

pub(super) fn store_left(word: u32, register: u32, offset: u32) -> u32 {
    word & (0xFFFF_FF00 << offset) | register >> (24 - offset)
}

pub(super) fn store_right(word: u32, register: u32, offset: u32) -> u32 {
    word & (0x00FF_FFFF >> (24 - offset)) | register << offset
}
