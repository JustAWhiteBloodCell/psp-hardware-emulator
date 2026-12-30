//! The instructions that use HI and LO. See docs/hardware/cpu.md#division

use crate::emitter::Emitter;
use cranelift_codegen::ir::{
    InstBuilder, Value,
    condcodes::IntCC,
    types::{I32, I64},
};
use psp_core::cpu::{Decoded, Registers};

/// The low six bits of the instruction.
mod function {
    pub const MFHI: u32 = 0x10;
    pub const MTHI: u32 = 0x11;
    pub const MFLO: u32 = 0x12;
    pub const MTLO: u32 = 0x13;
    pub const MULT: u32 = 0x18;
    pub const MULTU: u32 = 0x19;
    pub const DIV: u32 = 0x1A;
    pub const DIVU: u32 = 0x1B;
    pub const MADD: u32 = 0x1C;
}

impl Emitter<'_, '_> {
    pub fn multiplier(&mut self, instruction: Decoded) {
        let d = instruction.rd.into();
        let s = self.register(instruction.rs.into());
        let t = self.register(instruction.rt.into());
        match instruction.value & 0x3F {
            function::MFHI => {
                let value = self.register(Registers::HI);
                self.set(d, value);
            }
            function::MFLO => {
                let value = self.register(Registers::LO);
                self.set(d, value);
            }
            function::MTHI => self.set(Registers::HI, s),
            function::MTLO => self.set(Registers::LO, s),
            function::DIV => self.divide_signed(s, t),
            function::DIVU => self.divide_unsigned(s, t),
            function => self.multiply(function, s, t),
        }
    }

    /// `Operation::Multiplier` has only `mult`, `multu`, `madd` and `maddu` here.
    fn multiply(&mut self, function: u32, s: Value, t: Value) {
        let is_signed = matches!(function, function::MULT | function::MADD);
        let [s, t] = [s, t].map(|value| self.wide(value, is_signed));
        let product = self.builder.ins().imul(s, t);
        let result = if matches!(function, function::MULT | function::MULTU) {
            product
        } else {
            let (lo, hi) = (self.register(Registers::LO), self.register(Registers::HI));
            let [lo, hi] = [lo, hi].map(|value| self.wide(value, false));
            let bits = self.number(32);
            let hi = self.builder.ins().ishl(hi, bits);
            let old = self.builder.ins().bor(hi, lo);
            self.builder.ins().iadd(old, product)
        };
        let lo = self.builder.ins().ireduce(I32, result);
        let bits = self.number(32);
        let hi = self.builder.ins().ushr(result, bits);
        let hi = self.builder.ins().ireduce(I32, hi);
        self.set(Registers::LO, lo);
        self.set(Registers::HI, hi);
    }

    fn wide(&mut self, value: Value, is_signed: bool) -> Value {
        if is_signed {
            self.builder.ins().sextend(I64, value)
        } else {
            self.builder.ins().uextend(I64, value)
        }
    }

    fn divide_signed(&mut self, s: Value, t: Value) {
        let (zero, one, all) = (self.number(0), self.number(1), self.number(u32::MAX));
        let is_negative = self.builder.ins().icmp(IntCC::SignedLessThan, s, zero);
        let without = self.builder.ins().select(is_negative, one, all);
        self.divide(s, t, without, true);
    }

    fn divide_unsigned(&mut self, s: Value, t: Value) {
        let (half, all) = (self.number(0xFFFF), self.number(u32::MAX));
        let code = IntCC::UnsignedLessThanOrEqual;
        let is_small = self.builder.ins().icmp(code, s, half);
        let without = self.builder.ins().select(is_small, half, all);
        self.divide(s, t, without, false);
    }

    /// `without` is the quotient of a division by zero. The remainder is then `s`. With 64 bits, the
    /// smallest number divided by -1 is not too large.
    fn divide(&mut self, s: Value, t: Value, without: Value, is_signed: bool) {
        let (zero, one) = (self.number(0), self.number(1));
        let is_zero = self.builder.ins().icmp(IntCC::Equal, t, zero);
        let divisor = self.builder.ins().select(is_zero, one, t);
        let [a, b] = [s, divisor].map(|value| self.wide(value, is_signed));
        let quotient = if is_signed {
            self.builder.ins().sdiv(a, b)
        } else {
            self.builder.ins().udiv(a, b)
        };
        let product = self.builder.ins().imul(quotient, b);
        let remainder = self.builder.ins().isub(a, product);
        let [quotient, remainder] =
            [quotient, remainder].map(|value| self.builder.ins().ireduce(I32, value));
        let quotient = self.builder.ins().select(is_zero, without, quotient);
        let remainder = self.builder.ins().select(is_zero, s, remainder);
        self.set(Registers::LO, quotient);
        self.set(Registers::HI, remainder);
    }
}
