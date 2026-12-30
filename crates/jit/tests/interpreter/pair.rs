use jit::Runner;
use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
    saved_state::Origin,
};

/// The programs start here, near the end of a page of 4 KiB.
pub const CODE: u32 = 0x8800_0FE0;
/// Free RAM for the programs, in a page without code.
pub const DATA: u32 = 0x8810_0000;

/// The first machine has machine code from the first run of each block, and the second one does each
/// step.
pub struct Pair {
    pub machines: [Machine; 2],
}

pub fn machine() -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    let mut machine = Machine::new([0; 0x1000], nand, keys, GraphicsEngine::default());
    machine.check_events(false);
    // The first steps are never quiet. The ROM contains only `nop`.
    for _ in 0..4 {
        machine.step().unwrap();
    }
    machine
}

impl Pair {
    pub fn new(program: &[u32]) -> Self {
        Self::with_runner(Runner::new(0).unwrap(), program)
    }

    pub fn with_runner(runner: Runner, program: &[u32]) -> Self {
        let mut pair = Self {
            machines: [machine(), machine()],
        };
        pair.machines[0].cpu.set_translator(Box::new(runner));
        pair.put(CODE, program);
        pair.each(|machine| machine.cpu.set_pc(VirtAddr(CODE)));
        pair
    }

    pub fn each(&mut self, change: impl Fn(&mut Machine)) {
        self.machines.iter_mut().for_each(change);
    }

    pub fn put(&mut self, at: u32, words: &[u32]) {
        for (address, &word) in (at & 0x1FFF_FFFF..).step_by(4).zip(words) {
            self.each(|machine| machine.bus.write32(PhysAddr(address), word).unwrap());
        }
        self.end_block(PhysAddr((at & 0x1FFF_FFFF) + 4 * words.len() as u32));
        self.settle();
    }

    /// The step after a write is never quiet, so the interpreter does it. Here it is a `nop` of the
    /// boot ROM.
    fn settle(&mut self) {
        self.each(|machine| {
            let pc = machine.cpu.pc();
            machine.cpu.set_pc(VirtAddr(0xBFC0_0000));
            machine.step().unwrap();
            machine.cpu.set_pc(pc);
        });
    }

    /// A block that is longer than the run stays in the interpreter. Thus `sync` ends the block
    /// after each program, if the word there is `nop`.
    fn end_block(&mut self, at: PhysAddr) {
        const SYNC: u32 = 0x0000_000F;
        self.each(|machine| {
            if machine.bus.read32(at) == Ok(0) {
                machine.bus.write32(at, SYNC).unwrap();
            }
        });
    }

    pub fn set(&mut self, registers: &[(usize, u32)]) {
        for &(number, value) in registers {
            self.each(|machine| machine.cpu.set_register(number, value));
        }
    }

    /// Runs the code from this address, and gives register 2.
    pub fn run_from(&mut self, at: u32, steps: u64) -> u32 {
        self.each(|machine| machine.cpu.set_pc(VirtAddr(at)));
        self.run(steps)
    }

    /// Runs the two machines, compares them and gives register 2.
    pub fn run(&mut self, steps: u64) -> u32 {
        let [fast, slow] = &mut self.machines;
        fast.run(&mut 0, steps).unwrap();
        for _ in 0..steps {
            slow.step().unwrap();
        }
        assert_eq!(state(fast), state(slow));
        fast.cpu.register(2)
    }

    /// A saved state has all registers, also those of the FPU and the VFPU.
    pub fn compare_saved_states(&mut self) {
        let origin = Origin::new(b"the ROM", b"the image");
        let [fast, slow] = self
            .machines
            .each_mut()
            .map(|machine| machine.state_without_hash(&origin, 0).unwrap());
        assert!(fast == slow, "the states are different");
    }
}

/// The program counter, the registers and the data of the programs.
fn state(machine: &Machine) -> (VirtAddr, Vec<u32>, &[u8]) {
    let registers = (0..32).map(|number| machine.cpu.register(number)).collect();
    let data = PhysAddr(DATA & 0x1FFF_FFFF);
    let data = machine.bus.memory.slice(data, 0x100).unwrap();
    (machine.cpu.pc(), registers, data)
}
