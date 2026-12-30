//! The data that the machine code and the emulator share.

use psp_core::{
    address::VirtAddr,
    cpu::{Guest, Registers, Stored},
    fpu::{Action, Fpu},
    memory::Memory,
    vfpu::Vfpu,
};

pub const RAM_SIZE: usize = 32 << 20;
pub const PAGE_BITS: u32 = 12;
/// The answer of a call if `Cpu::step` must do the instruction.
pub const REFUSED: u64 = u64::MAX;

/// Why the machine code came back. Each other value of `exit` is the address of a link.
pub mod exit {
    /// The interpreter must do the next instruction.
    pub const INTERPRET: u64 = 0;
    /// The emulator must look for the next block.
    pub const FIND: u64 = 1;
}

/// The machine code uses the fields by their offsets.
#[repr(C)]
pub struct Context {
    pub registers: *mut Registers,
    pub fpu: *mut Fpu,
    pub vfpu: *mut Vfpu,
    /// The bytes of the main RAM.
    pub ram: *mut u8,
    /// One entry for each page of the main RAM. `NO_CODE` permits a store without a call.
    pub pages: *const u16,
    /// The table for jumps to a register.
    pub targets: *const Target,
    pub exit: u64,
    pub pc: u32,
    /// The instructions that can still run.
    pub remaining: u32,
    /// The usual state of the FPU: it is on, rounds to nearest and does not trap an inexact result.
    pub has_usual_fpu: u32,
    pub has_vfpu: u32,
    memory: *mut Memory,
    is_kernel: bool,
}

/// A block that a jump to a register can find.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Target {
    /// An address with an incorrect alignment is an empty entry.
    pub pc: u32,
    pub code: *const u8,
}

pub const TARGETS: usize = 4096;

impl Target {
    pub const EMPTY: Self = Self {
        pc: 1,
        code: std::ptr::null(),
    };
}

pub fn target_index(pc: u32) -> usize {
    pc as usize >> 2 & (TARGETS - 1)
}

/// The rounding mode, and the enable bit of the inexact exception.
/// See docs/hardware/fpu.md#control-registers
const UNUSUAL_STATUS: u32 = 3 | 1 << 7;

impl Context {
    /// Gives nothing if the memory has no main RAM. The context is correct only while the caller
    /// has the borrow of `guest`, and while nothing else uses it.
    pub fn new(guest: &mut Guest<'_>, targets: *const Target) -> Option<Self> {
        let ram = guest.memory.main_ram()?;
        if ram.size != RAM_SIZE || ram.pages != RAM_SIZE >> PAGE_BITS {
            return None;
        }
        let is_usual = guest.fpu.status() & UNUSUAL_STATUS == 0;
        Some(Self {
            ram: ram.bytes,
            pages: ram.places,
            registers: guest.registers,
            fpu: guest.fpu,
            vfpu: guest.vfpu,
            targets,
            exit: exit::INTERPRET,
            pc: guest.pc.0,
            remaining: guest.limit,
            has_usual_fpu: (guest.mode.has_fpu && is_usual).into(),
            has_vfpu: guest.mode.has_vfpu.into(),
            memory: guest.memory,
            is_kernel: guest.mode.is_kernel,
        })
    }
}

/// Does an access with the memory, and then gives new pointers to the machine code. An access through
/// `Memory` can end the use of the older pointers. See docs/jit.md#pointers-to-the-main-ram
///
/// # Safety
///
/// Only `Runner` starts the machine code, with a correct context that no other code uses.
unsafe fn with_memory<T>(context: *mut Context, access: impl FnOnce(&mut Memory, bool) -> T) -> T {
    // SAFETY: the caller promises this. The machine code keeps no reference.
    let context = unsafe { &mut *context };
    // SAFETY: `Context::new` got this pointer from a borrow that `Runner` still has. No newer borrow
    // of the memory exists.
    let memory = unsafe { &mut *context.memory };
    let result = access(memory, context.is_kernel);
    if let Some(ram) = memory.main_ram() {
        (context.ram, context.pages) = (ram.bytes, ram.places);
    }
    result
}

/// Each load that is not in the main RAM.
pub unsafe extern "C" fn load(context: *mut Context, at: u32, size: u32) -> u64 {
    let access =
        |memory: &mut Memory, is_kernel| psp_core::cpu::load(memory, VirtAddr(at), size, is_kernel);
    // SAFETY: only the machine code of `Runner` calls this.
    let value = unsafe { with_memory(context, access) };
    value.map_or(REFUSED, u64::from)
}

/// Each store that is not in the main RAM, and each store into a page with code.
pub unsafe extern "C" fn store(context: *mut Context, at: u32, value: u32, size: u32) -> u32 {
    let access = |memory: &mut Memory, is_kernel| -> Stored {
        psp_core::cpu::store(memory, VirtAddr(at), value, size, is_kernel)
    };
    // SAFETY: only the machine code of `Runner` calls this.
    let stored = unsafe { with_memory(context, access) };
    stored as u32
}

/// An FPU instruction with a rare operand or result. The machine code wrote the registers first.
pub unsafe extern "C" fn fpu(context: *mut Context, instruction: u32, rt: u32) -> u64 {
    // SAFETY: only `Runner` starts the machine code, with a correct context that no other code uses.
    let context = unsafe { &*context };
    // SAFETY: `Runner` has the borrow of this part during the call, and nothing else uses it. This
    // call gets no memory, so the pointers to the main RAM stay correct. A call that uses the memory
    // must go through `with_memory`.
    let fpu = unsafe { &mut *context.fpu };
    answer(fpu.try_execute(instruction, rt))
}

/// A VFPU instruction that is not a branch.
pub unsafe extern "C" fn vfpu(context: *mut Context, instruction: u32, rt: u32) -> u64 {
    // SAFETY: only `Runner` starts the machine code, with a correct context that no other code uses.
    let context = unsafe { &*context };
    // SAFETY: `Runner` has the borrow of this part during the call, and nothing else uses it. This
    // call gets no memory, so the pointers to the main RAM stay correct. A call that uses the memory
    // must go through `with_memory`.
    let vfpu = unsafe { &mut *context.vfpu };
    answer(vfpu.try_execute(instruction, rt))
}

fn answer(action: Option<Action>) -> u64 {
    match action {
        Some(Action::Continue) => 0,
        Some(Action::WriteCpuRegister(value)) => value.into(),
        // `Block` does not give a branch to these functions.
        Some(Action::Branch { .. }) | None => REFUSED,
    }
}
