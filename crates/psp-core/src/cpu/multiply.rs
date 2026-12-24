use super::{Cpu, Instruction, names::function};

impl Cpu {
    /// The instructions that use HI and LO. See docs/hardware/cpu.md#division
    pub(super) fn multiplier(&mut self, instruction: Instruction) {
        let (rs, rt) = (self.rs(instruction), self.rt(instruction));
        let signed = (i64::from(rs as i32) * i64::from(rt as i32)) as u64;
        let unsigned = u64::from(rs) * u64::from(rt);
        let old = u64::from(self.registers.hi) << 32 | u64::from(self.registers.lo);
        match instruction.function() {
            function::MFHI => self.registers.set(instruction.rd(), self.registers.hi),
            function::MTHI => self.registers.hi = rs,
            function::MFLO => self.registers.set(instruction.rd(), self.registers.lo),
            function::MTLO => self.registers.lo = rs,
            function::MULT => self.set_product(signed),
            function::MULTU => self.set_product(unsigned),
            function::DIV => self.set_quotient(divide_signed(rs as i32, rt as i32)),
            function::DIVU => self.set_quotient(divide_unsigned(rs, rt)),
            function::MADD => self.set_product(old.wrapping_add(signed)),
            function::MADDU => self.set_product(old.wrapping_add(unsigned)),
            function::MSUB => self.set_product(old.wrapping_sub(signed)),
            _ => self.set_product(old.wrapping_sub(unsigned)),
        }
    }

    fn set_product(&mut self, value: u64) {
        self.registers.hi = (value >> 32) as u32;
        self.registers.lo = value as u32;
    }

    fn set_quotient(&mut self, (quotient, remainder): (u32, u32)) {
        self.registers.hi = remainder;
        self.registers.lo = quotient;
    }
}

fn divide_signed(a: i32, b: i32) -> (u32, u32) {
    if b == 0 {
        let quotient = if a < 0 { 1 } else { u32::MAX };
        return (quotient, a as u32);
    }
    (a.wrapping_div(b) as u32, a.wrapping_rem(b) as u32)
}

fn divide_unsigned(a: u32, b: u32) -> (u32, u32) {
    if b == 0 {
        let quotient = if a <= 0xFFFF { 0xFFFF } else { u32::MAX };
        return (quotient, a);
    }
    (a / b, a % b)
}
