use super::{Cpu, Instruction, control::Control, names::function3, stop::Trap};

impl Cpu {
    /// Opcode `0x1F`. See docs/hardware/cpu.md#bit-and-byte-operations
    pub(super) fn special3(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        let rt = self.rt(instruction);
        match instruction.function() {
            function3::EXT => {
                let value = extract(instruction, self.rs(instruction))?;
                self.registers.set(instruction.rt(), value);
            }
            function3::INS => {
                let value = insert(instruction, self.rs(instruction), rt)?;
                self.registers.set(instruction.rt(), value);
            }
            function3::NO_EFFECT => {}
            function3::REORDER => {
                let value = reorder(instruction.shift(), rt);
                self.registers.set(instruction.rd(), value);
            }
            _ => return Err(Trap::unknown(instruction)),
        }
        Ok(Control::Next)
    }
}

/// The byte and bit operations. A console ignores some bits of the selection.
fn reorder(operation: u32, value: u32) -> u32 {
    match operation {
        0x00..=0x0F if operation & 1 == 0 => value.swap_bytes().rotate_left(16),
        0x00..=0x0F => value.swap_bytes(),
        0x10..=0x13 => value as i8 as u32,
        0x18..=0x1B => value as i16 as u32,
        _ => value.reverse_bits(),
    }
}

fn extract(instruction: Instruction, from: u32) -> Result<u32, Trap> {
    let first = instruction.shift();
    let size = instruction.rd() as u32 + 1;
    if first + size > 32 {
        return Err(Trap::unknown(instruction));
    }
    Ok(from >> first & mask(size))
}

fn insert(instruction: Instruction, from: u32, into: u32) -> Result<u32, Trap> {
    let first = instruction.shift();
    let last = instruction.rd() as u32;
    if last < first {
        return Err(Trap::unknown(instruction));
    }
    let mask = mask(last - first + 1) << first;
    Ok(into & !mask | from << first & mask)
}

fn mask(size: u32) -> u32 {
    u32::MAX >> (32 - size)
}
