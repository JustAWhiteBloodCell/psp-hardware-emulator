//! Runs the usual instructions from the decoded code. See docs/design.md#decoded-code

use super::{
    Cpu, Instruction, branch::LINK_REGISTER, code_page::CodePage, control::Control,
    decode::Decoded, decode::Operation, segment,
};
use crate::{
    address::{PhysAddr, VirtAddr},
    fault::Fault,
};

const REGISTER: u8 = 0x1F;

/// The memory as one CPU sees it. Each function gives nothing if there is no memory that it can
/// use at once, and it then changes nothing. The addresses have the correct alignment.
pub(crate) trait FastMemory {
    /// The instruction at this address, if this memory keeps decoded instructions.
    fn decoded(&mut self, at: PhysAddr) -> Option<Decoded>;
    /// The number of the first entry in the page of this address.
    fn first_entry(&self, at: PhysAddr) -> Option<usize>;
    /// The place of the next new page of code. It changes each time a page can lose its place.
    fn next_slot(&self) -> usize;
    /// The entry with this number. It is empty if there is no entry.
    fn entry(&self, number: usize) -> Decoded;
    fn load<const N: usize>(&mut self, at: PhysAddr) -> Option<[u8; N]>;
    fn store<const N: usize>(&mut self, at: PhysAddr, data: [u8; N]) -> Option<Result<(), Fault>>;
}

impl Cpu {
    /// Runs instructions that use only registers and memory, and gives their number. It stops
    /// before each other instruction and before the timer signal, and `step` does these.
    pub(crate) fn run_fast(&mut self, memory: &mut impl FastMemory, limit: u32) -> u32 {
        let limit = limit.min(self.fast_limit());
        let is_kernel = self.cop0.is_kernel();
        let mut done = 0;
        let mut page = CodePage::NONE;
        while done < limit {
            let Some(next) = self.run_next(memory, is_kernel, &mut page) else {
                break;
            };
            self.go_on(next);
            done += 1;
        }
        self.cop0.skip(done);
        done
    }

    /// The instructions before `step` must look at the interrupts or at the timer signal.
    #[inline]
    pub(super) fn fast_limit(&self) -> u32 {
        if self.halted || self.cop0.has_interrupt() {
            0
        } else {
            self.cop0.instructions_before_timer()
        }
    }

    /// The same as `continue_with`. The usual case is faster.
    #[inline]
    pub(super) fn go_on(&mut self, next: Control) {
        if next == Control::Next && self.slot == Control::Next {
            self.pc.0 = self.pc.0.wrapping_add(4);
        } else {
            self.continue_with(next);
        }
    }

    /// Gives nothing and changes nothing if `step` must do the instruction.
    #[expect(
        clippy::inline_always,
        reason = "a call for each instruction makes the emulator slower"
    )]
    #[inline(always)]
    pub(super) fn run_next(
        &mut self,
        memory: &mut impl FastMemory,
        is_kernel: bool,
        page: &mut CodePage,
    ) -> Option<Control> {
        let instruction = page.decoded(self.pc, is_kernel, memory)?;
        if self.slot == Control::Skip {
            // A jump still jumps there, so `step` does it.
            return (!instruction.is_jump()).then_some(Control::Next);
        }
        self.run_decoded(instruction, memory, is_kernel)
    }

    #[expect(
        clippy::inline_always,
        reason = "a call for each instruction makes the emulator slower"
    )]
    #[inline(always)]
    fn run_decoded(
        &mut self,
        instruction: Decoded,
        memory: &mut impl FastMemory,
        is_kernel: bool,
    ) -> Option<Control> {
        let Decoded {
            operation,
            value,
            rs: _,
            rt: _,
            rd: _,
        } = instruction;
        let [s, t, d] = [instruction.rs, instruction.rt, instruction.rd]
            .map(|register| usize::from(register & REGISTER));
        let (rs, rt) = (self.registers.get(s), self.registers.get(t));
        let at = Place {
            address: VirtAddr(rs.wrapping_add(value)),
            is_kernel,
        };
        let (target, result) = match operation {
            Operation::NotDecoded | Operation::Other => return None,
            Operation::Multiplier => {
                self.multiplier(Instruction(value));
                return Some(Control::Next);
            }
            Operation::Addu => (d, rs.wrapping_add(rt)),
            Operation::Subu => (d, rs.wrapping_sub(rt)),
            Operation::And => (d, rs & rt),
            Operation::Or => (d, rs | rt),
            Operation::Xor => (d, rs ^ rt),
            Operation::Nor => (d, !(rs | rt)),
            Operation::Slt => (d, u32::from((rs as i32) < rt as i32)),
            Operation::Sltu => (d, u32::from(rs < rt)),
            Operation::Movz => (if rt == 0 { d } else { 0 }, rs),
            Operation::Movn => (if rt == 0 { 0 } else { d }, rs),
            Operation::Max => (d, (rs as i32).max(rt as i32) as u32),
            Operation::Min => (d, (rs as i32).min(rt as i32) as u32),
            Operation::Sllv => (d, rt << (rs & 0x1F)),
            Operation::Srlv => (d, rt >> (rs & 0x1F)),
            Operation::Srav => (d, (rt as i32 >> (rs & 0x1F)) as u32),
            Operation::Sll => (d, rt << (value & 0x1F)),
            Operation::Srl => (d, rt >> (value & 0x1F)),
            Operation::Rotr => (d, rt.rotate_right(value & 0x1F)),
            Operation::Sra => (d, (rt as i32 >> (value & 0x1F)) as u32),
            Operation::Addiu => (t, rs.wrapping_add(value)),
            Operation::Slti => (t, u32::from((rs as i32) < value as i32)),
            Operation::Sltiu => (t, u32::from(rs < value)),
            Operation::Andi => (t, rs & value),
            Operation::Ori => (t, rs | value),
            Operation::Xori => (t, rs ^ value),
            Operation::Lui => (t, value << 16),
            Operation::Lb => (t, i8::from_le_bytes(at.load(memory)?) as u32),
            Operation::Lbu => (t, u8::from_le_bytes(at.load(memory)?).into()),
            Operation::Lh => (t, i16::from_le_bytes(at.load(memory)?) as u32),
            Operation::Lhu => (t, u16::from_le_bytes(at.load(memory)?).into()),
            Operation::Lw => (t, u32::from_le_bytes(at.load(memory)?)),
            Operation::Sb => return stored(at.store(memory, [rt as u8])),
            Operation::Sh => return stored(at.store(memory, (rt as u16).to_le_bytes())),
            Operation::Sw => return stored(at.store(memory, rt.to_le_bytes())),
            Operation::Part => return self.fast_part(Instruction(value), memory, is_kernel),
            Operation::Bits => return self.special3(Instruction(value)).ok(),
            Operation::Fpu => return self.fast_fpu(Instruction(value), rt),
            Operation::Lwc1 => return self.set_fpu_word(t, at.load(memory)?),
            Operation::Swc1 => return stored(at.store(memory, self.fpu_word(t)?)),
            Operation::LvS => return self.set_single(instruction.rd, at.load(memory)?),
            Operation::SvS => return stored(at.store(memory, self.single(instruction.rd)?)),
            Operation::LvQ => return self.set_quad(instruction.rd, at.load(memory)?),
            Operation::SvQ => return stored(at.store(memory, self.quad(instruction.rd)?)),
            Operation::Vfpu => return self.fast_vfpu(Instruction(value), rt),
            Operation::Beq => return Some(self.fast_branch(instruction, rs == rt)),
            Operation::Bne => return Some(self.fast_branch(instruction, rs != rt)),
            Operation::Blez => return Some(self.fast_branch(instruction, rs as i32 <= 0)),
            Operation::Bgtz => return Some(self.fast_branch(instruction, rs as i32 > 0)),
            Operation::Bltz => return Some(self.fast_branch(instruction, (rs as i32) < 0)),
            Operation::Bgez => return Some(self.fast_branch(instruction, rs as i32 >= 0)),
            Operation::J => return Some(self.fast_jump(value)),
            Operation::Jal => {
                self.registers.set(LINK_REGISTER, self.return_address());
                return Some(self.fast_jump(value));
            }
            Operation::Jr => return Some(Control::Jump(VirtAddr(rs & !3))),
            Operation::Jalr => {
                self.registers.set(d, self.return_address());
                return Some(Control::Jump(VirtAddr(rs & !3)));
            }
        };
        self.registers.set(target, result);
        Some(Control::Next)
    }

    fn fast_branch(&self, instruction: Decoded, is_taken: bool) -> Control {
        if is_taken {
            Control::Branch(VirtAddr(self.pc.0.wrapping_add(instruction.value)))
        } else if instruction.rd != 0 {
            Control::Skip
        } else {
            Control::NotTaken
        }
    }

    fn fast_jump(&self, target: u32) -> Control {
        let region = self.pc.0.wrapping_add(4) & 0xF000_0000;
        Control::Jump(VirtAddr(region | target))
    }
}

/// The place of a load or a store. The number of bytes gives the necessary alignment.
#[derive(Clone, Copy)]
struct Place {
    address: VirtAddr,
    is_kernel: bool,
}

impl Place {
    #[inline]
    fn load<const N: usize>(self, memory: &mut impl FastMemory) -> Option<[u8; N]> {
        memory.load(physical(self.address, N as u32, self.is_kernel)?)
    }

    #[inline]
    fn store<const N: usize>(
        self,
        memory: &mut impl FastMemory,
        data: [u8; N],
    ) -> Option<Result<(), Fault>> {
        memory.store(physical(self.address, N as u32, self.is_kernel)?, data)
    }
}

/// A store outside of a memory, or into the boot ROM, is for `step`.
pub(super) fn stored(result: Option<Result<(), Fault>>) -> Option<Control> {
    matches!(result, Some(Ok(()))).then_some(Control::Next)
}

/// Gives nothing if the access causes an exception or a stop.
#[inline]
pub(super) fn physical(at: VirtAddr, size: u32, is_kernel: bool) -> Option<PhysAddr> {
    let is_permitted = is_kernel || !segment::is_kernel_only(at);
    if !is_permitted || at.0 & (size - 1) != 0 {
        return None;
    }
    segment::translate(at)
}
