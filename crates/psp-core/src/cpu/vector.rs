//! The connection to the VFPU. See docs/hardware/vfpu.md#loads-and-stores.

use super::{Cpu, Exception, Instruction, control::Control, names::opcode, stop::Trap};
use crate::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    vfpu::{Size, Vector},
};

pub(super) const VFPU: u32 = 2;
const QUAD_BYTES: u32 = 16;
/// Bit 0 selects a row, and bit 1 selects a type of access.
const TRANSPOSED: u32 = 1;
pub(super) const SECOND_TYPE: u32 = 2;

impl Cpu {
    /// The VFPU instructions, and the loads and stores of its registers.
    pub(super) fn vector(
        &mut self,
        instruction: Instruction,
        bus: &mut impl Access,
    ) -> Result<Control, Trap> {
        if !self.processor.has_vfpu() {
            return Err(Trap::unknown(instruction));
        }
        if !self.cop0.is_coprocessor_on(VFPU) {
            return Err(Exception::Coprocessor(VFPU).into());
        }
        // The two low bits of the offset have a different function.
        let at = VirtAddr(
            self.data_address(instruction)
                .0
                .wrapping_sub(instruction.0 & 3),
        );
        match instruction.opcode() {
            opcode::LV_S => {
                let value = bus.read32(self.load_address(at, 4)?)?;
                let register = single_register(instruction);
                self.vfpu.write(register, [Some(value), None, None, None]);
            }
            opcode::SV_S => {
                let value = self.vfpu.read(single_register(instruction))[0];
                bus.write32(self.store_address(at, 4)?, value)?;
            }
            opcode::LV_Q | opcode::SV_Q => self.access_quad(instruction, at, bus)?,
            opcode::LVL_Q | opcode::SVL_Q => self.access_part(instruction, at, bus)?,
            _ => {
                let action = self.vfpu.execute(instruction.0, self.rt(instruction));
                let action = action.map_err(|_| Trap::unknown(instruction))?;
                return Ok(self.complete(instruction, action));
            }
        }
        Ok(Control::Next)
    }

    /// `lv.q` and `sv.q`.
    fn access_quad(
        &mut self,
        instruction: Instruction,
        at: VirtAddr,
        bus: &mut impl Access,
    ) -> Result<(), Trap> {
        let register = quad_register(instruction);
        if instruction.opcode() == opcode::SV_Q {
            let first = self.store_address(at, QUAD_BYTES)?;
            return store_lanes(bus, first, self.vfpu.read(register).map(Some));
        }
        if instruction.0 & SECOND_TYPE != 0 {
            return Err(Trap::unknown(instruction));
        }
        let first = self.load_address(at, QUAD_BYTES)?;
        let values = load_lanes(bus, first, 0..4)?;
        self.vfpu.write(register, values);
        Ok(())
    }

    /// `lvl.q`, `lvr.q`, `svl.q` and `svr.q` use one block of 16 bytes that is aligned.
    fn access_part(
        &mut self,
        instruction: Instruction,
        at: VirtAddr,
        bus: &mut impl Access,
    ) -> Result<(), Trap> {
        let register = quad_register(instruction);
        let word = (at.0 % QUAD_BYTES / 4) as usize;
        let is_right = instruction.0 & SECOND_TYPE != 0;
        // Word `distance` of the block and lane 0 of the register belong together.
        let (words, distance) = if is_right {
            (word..4, word)
        } else {
            (0..word + 1, word + 1)
        };
        if instruction.opcode() == opcode::LVL_Q {
            let first = block_of(self.load_address(at, 1)?);
            let mut values = load_lanes(bus, first, words)?;
            values.rotate_left(distance % 4);
            self.vfpu.write(register, values);
            return Ok(());
        }
        let first = block_of(self.store_address(at, 1)?);
        let mut values = self.vfpu.read(register);
        values.rotate_right(distance % 4);
        let is_stored = |lane| words.contains(&lane);
        let values = std::array::from_fn(|lane| is_stored(lane).then(|| values[lane]));
        store_lanes(bus, first, values)
    }
}

/// The number of the register for `lv.s` and `sv.s`.
pub(super) fn single_number(instruction: Instruction) -> u32 {
    instruction.rt() as u32 | (instruction.0 & 3) << 5
}

/// The number of the register for the accesses to four words.
pub(super) fn quad_number(instruction: Instruction) -> u32 {
    instruction.rt() as u32 | (instruction.0 & TRANSPOSED) << 5
}

fn single_register(instruction: Instruction) -> Vector {
    Vector::new(single_number(instruction), Size::Single)
}

fn quad_register(instruction: Instruction) -> Vector {
    Vector::new(quad_number(instruction), Size::Quad)
}

fn block_of(at: PhysAddr) -> PhysAddr {
    PhysAddr(at.0 & !(QUAD_BYTES - 1))
}

fn word_at(first: PhysAddr, word: usize) -> PhysAddr {
    PhysAddr(first.0 + word as u32 * 4)
}

fn load_lanes(
    bus: &mut impl Access,
    first: PhysAddr,
    words: std::ops::Range<usize>,
) -> Result<[Option<u32>; 4], Trap> {
    let mut values = [None; 4];
    for word in words {
        values[word] = Some(bus.read32(word_at(first, word))?);
    }
    Ok(values)
}

fn store_lanes(
    bus: &mut impl Access,
    first: PhysAddr,
    values: [Option<u32>; 4],
) -> Result<(), Trap> {
    for (word, value) in values.into_iter().enumerate() {
        if let Some(value) = value {
            bus.write32(word_at(first, word), value)?;
        }
    }
    Ok(())
}
