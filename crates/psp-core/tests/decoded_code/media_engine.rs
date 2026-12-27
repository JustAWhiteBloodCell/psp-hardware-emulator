//! The same comparison for the Media Engine, while the main CPU is halted. It has a different
//! memory map and no VFPU.

use crate::{
    encode::{NOP, immediate, jump},
    pair::{CODE, machine},
};
use psp_core::{
    access::Access,
    address::{PhysAddr, VirtAddr},
    machine::Machine,
    saved_state::Origin,
};

const HALT: u32 = 0x7000_0000;
const TO_HALT: u32 = 0x1000_FFFE;
const MAIN_CODE: u32 = 0x8820_0000;
const CLOCKS: PhysAddr = PhysAddr(0x1C10_0050);
/// The scratchpad of the main CPU. The local RAM of the Media Engine has it also.
const SCRATCHPAD: u32 = 0xA001_0000;
/// Coprocessors 1 and 2 are on.
const COPROCESSORS: u32 = 0b11 << 29;
/// `mtc0 $8, status`.
const SET_STATUS: u32 = 0x4088_6000;

struct Engines([Machine; 2]);

fn store(register: u32, base: u32, offset: u16) -> u32 {
    immediate(0x2B, register, base, offset)
}

fn load(register: u32, base: u32, offset: u16) -> u32 {
    immediate(0x23, register, base, offset)
}

fn add(value: u16) -> u32 {
    immediate(0x09, 2, 2, value)
}

fn physical(at: u32) -> PhysAddr {
    PhysAddr(at & 0x1FFF_FFFF)
}

impl Engines {
    fn new(program: &[u32]) -> Self {
        let mut engines = Self([machine(), machine()]);
        engines.put(MAIN_CODE, &[HALT, TO_HALT, NOP]);
        engines.put(CODE, program);
        engines.each(|machine| {
            machine.cpu.set_pc(VirtAddr(MAIN_CODE));
            machine.step().unwrap();
            machine.bus.write32(CLOCKS, 1).unwrap();
            machine.media_engine.cpu.set_pc(VirtAddr(CODE));
        });
        engines
    }

    fn each(&mut self, change: impl Fn(&mut Machine)) {
        self.0.iter_mut().for_each(change);
    }

    /// Writes as the main CPU.
    fn put(&mut self, at: u32, words: &[u32]) {
        for (at, &word) in (at..).step_by(4).zip(words) {
            self.each(|machine| machine.bus.write32(physical(at), word).unwrap());
        }
    }

    /// Writes as the Media Engine.
    fn put_local(&mut self, at: u32, words: &[u32]) {
        for (at, &word) in (at..).step_by(4).zip(words) {
            self.each(|machine| {
                let mut view = machine.media_engine.view(&mut machine.bus);
                view.write32(physical(at), word).unwrap();
            });
        }
    }

    fn set(&mut self, registers: &[(usize, u32)]) {
        for &(number, value) in registers {
            self.each(|machine| machine.media_engine.cpu.set_register(number, value));
        }
    }

    fn run_from(&mut self, at: u32, steps: u64) -> u32 {
        self.each(|machine| machine.media_engine.cpu.set_pc(VirtAddr(at)));
        self.run(steps)
    }

    /// Runs and compares the two machines, and gives register 2 of the Media Engine.
    fn run(&mut self, steps: u64) -> u32 {
        let [fast, slow] = &mut self.0;
        fast.run(&mut 0, steps).unwrap();
        (0..steps).for_each(|_| slow.step().unwrap());
        assert_eq!(registers(fast), registers(slow));
        fast.media_engine.cpu.register(2)
    }

    fn compare_saved_states(&mut self) {
        let origin = Origin::new(b"the ROM", b"the image");
        let states = self.0.each_mut();
        let [fast, slow] = states.map(|machine| machine.state_without_hash(&origin, 0).unwrap());
        assert!(fast == slow, "the states are different");
    }

    /// The two machines must stop at this step.
    fn assert_same_stop(&mut self, expected: u64, name: &str) {
        let [fast, slow] = &mut self.0;
        let mut step = 0;
        let stop = fast.run(&mut step, 20).unwrap_err();
        assert_eq!(step, expected, "{name}");
        (0..step).for_each(|_| slow.step().unwrap());
        assert_eq!(slow.step().unwrap_err(), stop, "{name}");
        assert_eq!(registers(fast), registers(slow), "{name}");
    }
}

fn registers(machine: &Machine) -> (VirtAddr, Vec<u32>) {
    let cpu = &machine.media_engine.cpu;
    (
        cpu.pc(),
        (0..32).map(|number| cpu.register(number)).collect(),
    )
}

/// Each address has a different value for the main CPU.
#[test]
fn an_access_uses_the_memory_of_the_media_engine() {
    for (at, is_shared) in [
        (SCRATCHPAD, false),
        (0xA000_0000, false),
        (0xA01F_FFFC, false),
        (0xA810_0000, true),
        (0xBFD0_0000, true),
        // The memory of the VME is a device.
        (0xA400_0000, false),
    ] {
        let mut engines = Engines::new(&[load(2, 9, 0), store(8, 9, 0), load(2, 9, 0), NOP]);
        engines.put_local(at, &[0x55]);
        if at != 0xA000_0000 && at != 0xA01F_FFFC && !is_shared {
            engines.put(at, &[0x77]);
        }
        engines.set(&[(8, 0x1234), (9, at)]);
        assert_eq!(engines.run(1), 0x55, "{at:#x}");
        assert_eq!(engines.run(3), 0x1234, "{at:#x}");
        if at == SCRATCHPAD || is_shared {
            let expected = if is_shared { 0x1234 } else { 0x77 };
            engines.each(|machine| {
                assert_eq!(machine.bus.read32(physical(at)), Ok(expected), "{at:#x}");
            });
        }
        engines.compare_saved_states();
    }
}

/// The main CPU can use this memory, and we do not know if the Media Engine can.
#[test]
fn an_access_to_the_graphics_memory_stops_at_the_same_step() {
    for (name, instruction) in [("load", load(2, 9, 0)), ("store", store(8, 9, 0))] {
        let mut engines = Engines::new(&[add(1), add(1), instruction]);
        engines.set(&[(9, 0xA402_8000)]);
        engines.assert_same_stop(2, name);
    }
}

#[test]
fn the_media_engine_has_no_vfpu() {
    for (name, opcode) in [
        ("lv.s", 0x32),
        ("sv.s", 0x3A),
        ("lv.q", 0x36),
        ("sv.q", 0x3E),
    ] {
        let mut engines = Engines::new(&[SET_STATUS, add(1), immediate(opcode, 0, 9, 0)]);
        engines.set(&[(8, COPROCESSORS), (9, 0xA810_0000)]);
        engines.assert_same_stop(2, name);
    }
}

#[test]
fn the_media_engine_has_an_fpu() {
    // `mtc1 $9, $f1`, `add.s $f2, $f1, $f1` and `mfc1 $2, $f2`.
    let code = [SET_STATUS, 0x4489_0800, 0x4601_0880, 0x4402_1000];
    let mut engines = Engines::new(&code);
    engines.set(&[(8, COPROCESSORS), (9, 1.5_f32.to_bits())]);
    assert_eq!(engines.run(4), 3.0_f32.to_bits());
    engines.compare_saved_states();
}

#[test]
fn code_that_changes_is_never_old() {
    let mut engines = Engines::new(&[store(8, 9, 0), add(1), jump(2, CODE), NOP]);
    engines.set(&[(8, add(1)), (9, CODE + 4)]);
    assert_eq!(engines.run(4), 1);
    engines.set(&[(8, add(5))]);
    assert_eq!(engines.run(4), 6, "a store of the Media Engine");
    engines.put(CODE, &[NOP, add(0x10)]);
    assert_eq!(engines.run(4), 0x16, "a store of the main CPU");
    engines.each(|machine| {
        let memory = &mut machine.bus.memory;
        let place = memory.slice_mut(physical(CODE + 4), 4).unwrap();
        place.copy_from_slice(&add(0x100).to_le_bytes());
    });
    assert_eq!(engines.run(4), 0x116, "a write of a device");
}

/// The main CPU has different code at the same address.
#[test]
fn code_in_the_local_ram_sees_its_changes() {
    let mut engines = Engines::new(&[]);
    engines.put(SCRATCHPAD, &[add(0x700); 4]);
    for value in 1..4 {
        engines.set(&[(2, 0)]);
        engines.put_local(SCRATCHPAD, &[add(value); 4]);
        let sum = engines.run_from(SCRATCHPAD, 4);
        assert_eq!(sum, 4 * u32::from(value));
    }
}
