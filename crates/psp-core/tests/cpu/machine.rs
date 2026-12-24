use crate::encode::{mfc0, mtc0};
use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    bus::Bus,
    cpu::{Cpu, StopCause},
    memory::Memory,
    processor::Processor,
};

/// The programs of the tests start here.
pub const CODE: u32 = 0x8800_0000;
/// The exception handler of the tests.
pub const HANDLER: u32 = 0x8800_0800;
/// The helper functions put their instructions here.
const SCRATCH: u32 = 0x8800_0F00;
/// Free RAM for the tests.
pub const DATA: u32 = 0x8800_1000;

pub struct Machine {
    pub cpu: Cpu,
    pub bus: Bus,
}

impl Machine {
    pub fn new(program: &[u32]) -> Self {
        Self::for_processor(Processor::Main, program)
    }

    pub fn for_processor(processor: Processor, program: &[u32]) -> Self {
        let mut machine = Self {
            cpu: Cpu::new(processor),
            bus: Bus::new(Memory::new([0; 0x1000])),
        };
        for (address, &word) in (CODE..).step_by(4).zip(program) {
            machine.store(address, word);
        }
        machine.cpu.set_pc(VirtAddr(CODE));
        machine
    }

    pub fn with(mut self, registers: &[(usize, u32)]) -> Self {
        for &(number, value) in registers {
            self.cpu.set_register(number, value);
        }
        self
    }

    pub fn run(mut self, steps: usize) -> Self {
        for _ in 0..steps {
            self.cpu.step(&mut self.bus).unwrap();
        }
        self
    }

    /// Sets the handler address, and then the status register.
    pub fn with_status(mut self, status: u32) -> Self {
        self.set_cop0(cop0::EBASE, HANDLER);
        self.set_cop0(cop0::STATUS, status);
        self
    }

    pub fn cop0(&mut self, register: u32) -> u32 {
        self.run_aside(mfc0(1, register), 0)
    }

    pub fn set_cop0(&mut self, register: u32, value: u32) {
        self.run_aside(mtc0(1, register), value);
    }

    /// Runs one instruction at a different address, and keeps `$1` and the
    /// program counter. It gives the value of `$1` after the instruction.
    fn run_aside(&mut self, instruction: u32, value: u32) -> u32 {
        let (pc, old) = (self.cpu.pc(), self.cpu.register(1));
        self.store(SCRATCH, instruction);
        self.cpu.set_pc(VirtAddr(SCRATCH));
        self.cpu.set_register(1, value);
        self.cpu.step(&mut self.bus).unwrap();
        let result = self.cpu.register(1);
        self.cpu.set_register(1, old);
        self.cpu.set_pc(pc);
        result
    }

    pub fn stop(&mut self) -> StopCause {
        self.cpu.step(&mut self.bus).unwrap_err().cause
    }

    pub fn load(&mut self, address: u32) -> u32 {
        self.bus.read32(PhysAddr(address & 0x1FFF_FFFF)).unwrap()
    }

    pub fn store(&mut self, address: u32, value: u32) {
        let at = PhysAddr(address & 0x1FFF_FFFF);
        self.bus.write32(at, value).unwrap();
    }
}

/// Runs one instruction with `$2` and `$3` as inputs, and gives `$1`.
pub fn result(instruction: u32, second: u32, third: u32) -> u32 {
    let registers = [(1, 0xDEAD_BEEF), (2, second), (3, third)];
    let machine = Machine::new(&[instruction]).with(&registers).run(1);
    machine.cpu.register(1)
}

/// The numbers of the COP0 registers.
pub mod cop0 {
    pub const BAD_ADDRESS: u32 = 8;
    pub const COUNT: u32 = 9;
    pub const COMPARE: u32 = 11;
    pub const STATUS: u32 = 12;
    pub const CAUSE: u32 = 13;
    pub const EPC: u32 = 14;
    pub const CONFIG: u32 = 16;
    pub const SYSCALL_CODE: u32 = 21;
    pub const CPU_ID: u32 = 22;
    pub const EBASE: u32 = 25;
    pub const TAG_LOW: u32 = 28;
    pub const TAG_HIGH: u32 = 29;
    pub const ERROR_EPC: u32 = 30;
}
