use super::{Cpu, Exception, Instruction, control::Control, names::function, stop::Trap};

/// The code has 20 bits, and COP0 gives it times 4.
const SYSCALL_CODE: u32 = 0x003F_FFFC;

impl Cpu {
    /// Opcode 0. The low 6 bits select the operation.
    pub(super) fn special(&mut self, instruction: Instruction) -> Result<Control, Trap> {
        match instruction.function() {
            function::JR | function::JALR => return Ok(self.jump_to_register(instruction)),
            function::MFHI..=function::MTLO
            | function::MULT..=function::MADDU
            | function::MSUB
            | function::MSUBU => self.multiplier(instruction),
            function::SYNC => {}
            function::SYSCALL => {
                self.cop0.syscall_code = instruction.0 >> 6 << 2 & SYSCALL_CODE;
                return Err(Exception::Syscall.into());
            }
            function::BREAK => return Err(Exception::Breakpoint.into()),
            _ => {
                if let Some(value) = self.operation(instruction)? {
                    self.registers.set(instruction.rd(), value);
                }
            }
        }
        Ok(Control::Next)
    }

    /// Gives no value if a conditional move does not move.
    fn operation(&self, instruction: Instruction) -> Result<Option<u32>, Trap> {
        let (rs, rt) = (self.rs(instruction), self.rt(instruction));
        let value = match instruction.function() {
            function::SLL => rt << instruction.shift(),
            function::SRL if instruction.rs() & 1 == 0 => rt >> instruction.shift(),
            function::SRL => rt.rotate_right(instruction.shift()),
            function::SRA => shift_right_signed(rt, instruction.shift()),
            function::SLLV => rt << (rs & 0x1F),
            function::SRLV if instruction.shift() & 1 == 0 => rt >> (rs & 0x1F),
            function::SRLV => rt.rotate_right(rs & 0x1F),
            function::SRAV => shift_right_signed(rt, rs & 0x1F),
            function::MOVZ => return Ok((rt == 0).then_some(rs)),
            function::MOVN => return Ok((rt != 0).then_some(rs)),
            function::CLZ => rs.leading_zeros(),
            function::CLO => rs.leading_ones(),
            function::ADD => add(rs, rt)?,
            function::ADDU => rs.wrapping_add(rt),
            function::SUB => subtract(rs, rt)?,
            function::SUBU => rs.wrapping_sub(rt),
            function::AND => rs & rt,
            function::OR => rs | rt,
            function::XOR => rs ^ rt,
            function::NOR => !(rs | rt),
            function::SLT => u32::from((rs as i32) < rt as i32),
            function::SLTU => u32::from(rs < rt),
            function::MAX => (rs as i32).max(rt as i32) as u32,
            function::MIN => (rs as i32).min(rt as i32) as u32,
            _ => return Err(Trap::unknown(instruction)),
        };
        Ok(Some(value))
    }
}

fn shift_right_signed(value: u32, distance: u32) -> u32 {
    (value as i32 >> distance) as u32
}

pub(super) fn add(a: u32, b: u32) -> Result<u32, Trap> {
    let sum = (a as i32).checked_add(b as i32);
    sum.map(|sum| sum as u32).ok_or(Exception::Overflow.into())
}

fn subtract(a: u32, b: u32) -> Result<u32, Trap> {
    let difference = (a as i32).checked_sub(b as i32);
    difference
        .map(|difference| difference as u32)
        .ok_or(Exception::Overflow.into())
}
