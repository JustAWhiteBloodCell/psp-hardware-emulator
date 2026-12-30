//! The instructions with opcode `0x1F`. See docs/hardware/cpu.md#bit-and-byte-operations

use crate::emitter::Emitter;
use cranelift_codegen::ir::{
    InstBuilder,
    types::{I8, I16, I32},
};
use psp_core::cpu::Decoded;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bits {
    Extract { first: u32, size: u32 },
    Insert { first: u32, size: u32 },
    SignOfByte,
    SignOfHalf,
}

impl Bits {
    /// Gives nothing for the rare ones, which the interpreter does.
    pub fn new(instruction: u32) -> Option<Self> {
        let (first, rd) = (instruction >> 6 & 0x1F, instruction >> 11 & 0x1F);
        match instruction & 0x3F {
            0x00 if first + rd < 32 => Some(Self::Extract {
                first,
                size: rd + 1,
            }),
            0x04 if rd >= first => Some(Self::Insert {
                first,
                size: rd - first + 1,
            }),
            0x20 if matches!(first, 0x10..=0x13) => Some(Self::SignOfByte),
            0x20 if matches!(first, 0x18..=0x1B) => Some(Self::SignOfHalf),
            _ => None,
        }
    }
}

impl Emitter<'_, '_> {
    pub fn bit_operation(&mut self, instruction: Decoded) {
        let Some(operation) = Bits::new(instruction.value) else {
            return;
        };
        let rt = self.register(instruction.rt.into());
        let rs = self.register(instruction.rs.into());
        let (target, value) = match operation {
            Bits::Extract { first, size } => {
                let first = self.number(first);
                let mask = self.number(u32::MAX >> (32 - size));
                let value = self.builder.ins().ushr(rs, first);
                (instruction.rt.into(), self.builder.ins().band(value, mask))
            }
            Bits::Insert { first, size } => {
                let mask = u32::MAX >> (32 - size) << first;
                let (first, inside, outside) =
                    (self.number(first), self.number(mask), self.number(!mask));
                let new = self.builder.ins().ishl(rs, first);
                let new = self.builder.ins().band(new, inside);
                let old = self.builder.ins().band(rt, outside);
                (instruction.rt.into(), self.builder.ins().bor(old, new))
            }
            Bits::SignOfByte | Bits::SignOfHalf => {
                let kind = if operation == Bits::SignOfByte {
                    I8
                } else {
                    I16
                };
                let part = self.builder.ins().ireduce(kind, rt);
                let value = self.builder.ins().sextend(I32, part);
                (instruction.rd.into(), value)
            }
        };
        self.set(target, value);
    }
}
