use psp_core::{
    address::{PhysAddr, VirtAddr},
    bus::Bus,
    cpu::{Cpu, StopCause},
    memory::Memory,
};

/// The programs of the tests start here.
pub const CODE: u32 = 0x8800_0000;
/// Free RAM for the tests.
pub const DATA: u32 = 0x8800_1000;

pub struct Machine {
    pub cpu: Cpu,
    pub bus: Bus,
}

impl Machine {
    pub fn new(program: &[u32]) -> Self {
        let mut machine = Self {
            cpu: Cpu::new(),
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
