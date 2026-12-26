//! The registers of the system control coprocessor. See docs/hardware/cpu.md#cop0-registers

use super::Exception;
use crate::{
    address::VirtAddr,
    saved_state::{Section, StateError, Value},
};

const INTERRUPT_ENABLE: u32 = 1;
const EXCEPTION_LEVEL: u32 = 1 << 1;
const ERROR_LEVEL: u32 = 1 << 2;
const MODE: u32 = 3 << 3;
const INTERRUPT_BITS: u32 = 0xFF00;
const SOFT_RESET: u32 = 1 << 20;
const TLB_SHUTDOWN: u32 = 1 << 21;
const BOOT_VECTORS: u32 = 1 << 22;
const FIRST_COPROCESSOR: u32 = 28;

const SOFTWARE_INTERRUPTS: u32 = 3 << 8;
const CONTROLLER_INTERRUPT: u32 = 1 << 10;
const TIMER_INTERRUPT: u32 = 1 << 15;
const IN_DELAY_SLOT: u32 = 1 << 31;

/// The two caches have 16 KiB each.
const CACHE_SIZES: u32 = 2 << 9 | 2 << 6;

mod number {
    pub const BAD_ADDRESS: usize = 8;
    pub const COUNT: usize = 9;
    pub const COMPARE: usize = 11;
    pub const STATUS: usize = 12;
    pub const CAUSE: usize = 13;
    pub const EPC: usize = 14;
    pub const VERSION: usize = 15;
    pub const CONFIG: usize = 16;
    pub const SYSCALL_CODE: usize = 21;
    pub const CPU_ID: usize = 22;
    pub const SECOND_CACHE: usize = 24;
    pub const EBASE: usize = 25;
    pub const TAG_LOW: usize = 28;
    pub const TAG_HIGH: usize = 29;
    pub const ERROR_EPC: usize = 30;
}

pub(super) struct Cop0 {
    /// `cfc0` and `ctc0` use these registers. They have no function in the CPU.
    pub control: [u32; 32],
    pub controller_signal: bool,
    pub cpu_id: u32,
    pub syscall_code: u32,
    pub tags: [u32; 2],
    status: u32,
    /// The cause without the signals of the controller and the timer.
    cause: u32,
    timer_signal: bool,
    count: u32,
    compare: u32,
    bad_address: u32,
    epc: u32,
    error_epc: u32,
    ebase: u32,
}

impl Cop0 {
    pub fn new(cpu_id: u32) -> Self {
        Self {
            control: [0; 32],
            controller_signal: false,
            cpu_id,
            syscall_code: 0,
            tags: [0; 2],
            status: BOOT_VECTORS | ERROR_LEVEL,
            cause: 0,
            timer_signal: false,
            count: 0,
            compare: 0,
            bad_address: 0,
            epc: 0,
            error_epc: 0,
            ebase: 0,
        }
    }

    /// `new` is a power-on. See docs/hardware/cpu.md#reset
    pub fn reset(&mut self, pc: VirtAddr, is_in_slot: bool) {
        self.error_epc = restart_address(pc, is_in_slot);
        self.status = self.status & !TLB_SHUTDOWN | BOOT_VECTORS | SOFT_RESET | ERROR_LEVEL;
    }

    /// Gives no value for a register that we do not know.
    pub fn read(&self, register: usize) -> Option<u32> {
        Some(match register {
            number::BAD_ADDRESS => self.bad_address,
            number::COUNT => self.count,
            number::COMPARE => self.compare,
            number::STATUS => self.status,
            number::CAUSE => self.cause(),
            number::EPC => self.epc,
            // A guess. See docs/hardware/cpu.md#cop0-registers
            number::VERSION => 0,
            number::CONFIG => CACHE_SIZES,
            number::SYSCALL_CODE => self.syscall_code,
            number::CPU_ID => self.cpu_id,
            // A PSP-1000 has no second-level cache.
            number::SECOND_CACHE => 0,
            number::EBASE => self.ebase,
            number::TAG_LOW => self.tags[0],
            number::TAG_HIGH => self.tags[1],
            number::ERROR_EPC => self.error_epc,
            _ => return None,
        })
    }

    pub fn write(&mut self, register: usize, value: u32) -> Option<()> {
        match register {
            number::COUNT => self.count = value,
            number::COMPARE => {
                self.compare = value;
                self.timer_signal = false;
            }
            number::STATUS => self.status = value,
            number::CAUSE => {
                self.cause = self.cause & !SOFTWARE_INTERRUPTS | value & SOFTWARE_INTERRUPTS;
            }
            number::EPC => self.epc = value,
            // It is always off.
            number::SECOND_CACHE if value == 0 => {}
            number::EBASE => self.ebase = value,
            number::TAG_LOW => self.tags[0] = value,
            number::TAG_HIGH => self.tags[1] = value,
            number::ERROR_EPC => self.error_epc = value,
            _ => return None,
        }
        Some(())
    }

    /// `mfic` and `mtic` use this switch. See docs/hardware/cpu.md#interrupts
    pub fn interrupt_switch(&self) -> u32 {
        self.status & INTERRUPT_ENABLE
    }

    pub fn set_interrupt_switch(&mut self, value: u32) {
        self.status = self.status & !INTERRUPT_ENABLE | value & INTERRUPT_ENABLE;
    }

    pub fn advance(&mut self) {
        self.count = self.count.wrapping_add(1);
        if self.count == self.compare {
            self.timer_signal = true;
        }
    }

    /// How many times `advance` only counts.
    pub fn instructions_before_timer(&self) -> u32 {
        if self.timer_signal {
            u32::MAX
        } else {
            self.compare.wrapping_sub(self.count).wrapping_sub(1)
        }
    }

    /// The same as this number of calls of `advance`. See `instructions_before_timer` for the limit.
    pub fn skip(&mut self, instructions: u32) {
        self.count = self.count.wrapping_add(instructions);
    }

    pub fn is_kernel(&self) -> bool {
        self.status & MODE == 0 || self.status & (EXCEPTION_LEVEL | ERROR_LEVEL) != 0
    }

    pub fn is_coprocessor_on(&self, coprocessor: u32) -> bool {
        self.status >> (FIRST_COPROCESSOR + coprocessor) & 1 != 0
    }

    /// An active interrupt that the status register does not mask.
    pub fn has_interrupt(&self) -> bool {
        self.cause() & self.status & INTERRUPT_BITS != 0
    }

    pub fn accepts_interrupts(&self) -> bool {
        let level = self.status & (INTERRUPT_ENABLE | EXCEPTION_LEVEL | ERROR_LEVEL);
        level == INTERRUPT_ENABLE
    }

    /// Gives the address of the handler, or nothing if we do not know it.
    /// See docs/hardware/cpu.md#exceptions
    pub fn enter(
        &mut self,
        exception: Exception,
        pc: VirtAddr,
        is_in_slot: bool,
    ) -> Option<VirtAddr> {
        if self.status & BOOT_VECTORS != 0 {
            return None;
        }
        let kept = self.cause & SOFTWARE_INTERRUPTS;
        let mut slot_bit = self.cause & IN_DELAY_SLOT;
        if self.status & EXCEPTION_LEVEL == 0 {
            slot_bit = if is_in_slot { IN_DELAY_SLOT } else { 0 };
            self.epc = restart_address(pc, is_in_slot);
        }
        self.cause = slot_bit | kept | exception.cause_bits();
        if let Exception::AddressLoad(at) | Exception::AddressStore(at) = exception {
            self.bad_address = at.0;
        }
        self.status |= EXCEPTION_LEVEL;
        Some(VirtAddr(self.ebase))
    }

    /// Gives the address where the program continues.
    pub fn leave(&mut self) -> VirtAddr {
        if self.status & ERROR_LEVEL != 0 {
            self.status &= !ERROR_LEVEL;
            return VirtAddr(self.error_epc);
        }
        self.status &= !EXCEPTION_LEVEL;
        VirtAddr(self.epc)
    }

    fn cause(&self) -> u32 {
        let signal = |is_active, bit| if is_active { bit } else { 0 };
        self.cause
            | signal(self.controller_signal, CONTROLLER_INTERRUPT)
            | signal(self.timer_signal, TIMER_INTERRUPT)
    }
}

/// The branch, if the instruction is in its delay slot.
fn restart_address(pc: VirtAddr, is_in_slot: bool) -> u32 {
    pc.0.wrapping_sub(if is_in_slot { 4 } else { 0 })
}

impl Exception {
    /// The exception code, and the number of a coprocessor that is off.
    fn cause_bits(self) -> u32 {
        let code = match self {
            Self::Interrupt => 0,
            Self::AddressLoad(_) => 4,
            Self::AddressStore(_) => 5,
            Self::Syscall => 8,
            Self::Breakpoint => 9,
            Self::Coprocessor(number) => return number << FIRST_COPROCESSOR | 11 << 2,
            Self::Overflow => 12,
            Self::FloatingPoint => 15,
        };
        code << 2
    }
}

impl Value for Cop0 {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            control,
            controller_signal,
            // The construction of the CPU gives it.
            cpu_id: _,
            syscall_code,
            tags,
            status,
            cause,
            timer_signal,
            count,
            compare,
            bad_address,
            epc,
            error_epc,
            ebase,
        } = self;
        section.value(control)?;
        section.value(controller_signal)?;
        section.value(syscall_code)?;
        section.value(tags)?;
        section.value(status)?;
        section.value(cause)?;
        section.value(timer_signal)?;
        section.value(count)?;
        section.value(compare)?;
        section.value(bad_address)?;
        section.value(epc)?;
        section.value(error_epc)?;
        section.value(ebase)
    }
}
