//! The calculations. Each one agrees with `run_decoded` of the interpreter.

#![expect(
    clippy::wildcard_enum_match_arm,
    reason = "each module does one group of the operations, and `block.rs` refuses unknown ones"
)]

use crate::emitter::Emitter;
use cranelift_codegen::ir::{InstBuilder, Value, condcodes::IntCC, types::I32};
use psp_core::cpu::{Decoded, Operation};

impl Emitter<'_, '_> {
    pub fn calculation(&mut self, instruction: Decoded) {
        use Operation::{
            Addiu, Addu, And, Andi, Lui, Max, Min, Movn, Movz, Nor, Or, Ori, Rotr, Sll, Sllv, Slt,
            Slti, Sltiu, Sltu, Sra, Srav, Srl, Srlv, Subu, Xor, Xori,
        };
        let (d, t) = (instruction.rd.into(), instruction.rt.into());
        let rs = self.register(instruction.rs.into());
        let rt = self.register(t);
        let value = self.number(instruction.value);
        let (target, result) = match instruction.operation {
            Slt => (d, self.compare(IntCC::SignedLessThan, rs, rt)),
            Slti => (t, self.compare(IntCC::SignedLessThan, rs, value)),
            Sltu => (d, self.compare(IntCC::UnsignedLessThan, rs, rt)),
            Sltiu => (t, self.compare(IntCC::UnsignedLessThan, rs, value)),
            Movz | Movn => {
                let old = self.register(d);
                let zero = self.number(0);
                let is_zero = self.builder.ins().icmp(IntCC::Equal, rt, zero);
                let is_movz = instruction.operation == Movz;
                let (zero, other) = if is_movz { (rs, old) } else { (old, rs) };
                (d, self.builder.ins().select(is_zero, zero, other))
            }
            Nor => {
                let either = self.builder.ins().bor(rs, rt);
                (d, self.builder.ins().bnot(either))
            }
            Addu => (d, self.builder.ins().iadd(rs, rt)),
            Subu => (d, self.builder.ins().isub(rs, rt)),
            And => (d, self.builder.ins().band(rs, rt)),
            Or => (d, self.builder.ins().bor(rs, rt)),
            Xor => (d, self.builder.ins().bxor(rs, rt)),
            Max => (d, self.builder.ins().smax(rs, rt)),
            Min => (d, self.builder.ins().smin(rs, rt)),
            // Cranelift uses only the five low bits of a distance, as the CPU does.
            Sllv => (d, self.builder.ins().ishl(rt, rs)),
            Srlv => (d, self.builder.ins().ushr(rt, rs)),
            Srav => (d, self.builder.ins().sshr(rt, rs)),
            Sll => (d, self.builder.ins().ishl(rt, value)),
            Srl => (d, self.builder.ins().ushr(rt, value)),
            Rotr => (d, self.builder.ins().rotr(rt, value)),
            Sra => (d, self.builder.ins().sshr(rt, value)),
            Addiu => (t, self.builder.ins().iadd(rs, value)),
            Andi => (t, self.builder.ins().band(rs, value)),
            Ori => (t, self.builder.ins().bor(rs, value)),
            Xori => (t, self.builder.ins().bxor(rs, value)),
            Lui => (t, self.number(instruction.value << 16)),
            other => unreachable!("a block has no {other:?} here"),
        };
        self.set(target, result);
    }

    fn compare(&mut self, code: IntCC, a: Value, b: Value) -> Value {
        let result = self.builder.ins().icmp(code, a, b);
        self.builder.ins().uextend(I32, result)
    }
}
