//! A CPU that continues from its saved state does the same as the first one.

use crate::{
    encode::{HALT, NOP, compare_zero, immediate, jump, mfc0, mtc0, mtic, ori, special},
    machine::{CODE, DATA, Machine, cop0},
};
use psp_core::{
    cpu::Cpu,
    processor::Processor,
    saved_state::{Section, StateError},
};

fn save(cpu: &mut Cpu) -> Vec<u8> {
    let mut section = Section::save("CPU");
    cpu.state(&mut section).unwrap();
    section.into_bytes()
}

fn load(bytes: &[u8]) -> Result<Cpu, StateError> {
    let mut cpu = Cpu::new(Processor::Main);
    let mut section = Section::load("CPU", bytes);
    cpu.state(&mut section)?;
    section.end()?;
    Ok(cpu)
}

const LL: u32 = 0x30;
const SC: u32 = 0x38;
const LUI: u32 = 0x0F;
/// All coprocessors are on, and the interrupt of the timer has no mask.
const STATUS: u32 = 7 << 28 | 1 << 15 | 1;
const TIMER_STEPS: u32 = 60;

/// The program counter and the registers, without the code that the test examines.
fn registers(cpu: &Cpu) -> (u32, [u32; 32]) {
    let registers = std::array::from_fn(|number| cpu.register(number));
    (cpu.pc().0, registers)
}

/// Uses all parts of the CPU, with a branch, a halt and an interrupt of the timer.
fn program() -> Vec<u32> {
    let target = CODE + 13 * 4;
    vec![
        ori(2, 0, 0x1234),
        immediate(LUI, 3, 0, (DATA >> 16) as u16),
        ori(3, 3, DATA as u16),
        special(0x19, 0, 3, 2, 0), // multu $3, $2
        immediate(LL, 4, 3, 0),
        special(0x12, 5, 0, 0, 0), // mflo $5
        immediate(SC, 5, 3, 0),
        0x4482_0800,   // mtc1 $2, $f1
        0x4480_1000,   // mtc1 $0, $f2
        0x4601_1082,   // mul.s $f2, $f2, $f1
        0x46_01_10_3C, // c.lt.s $f2, $f1
        jump(2, target),
        compare_zero(1, 0, 0), // bgez, a branch in the delay slot
        NOP,
        0xD021_8080, // vrndi.q
        0x48E2_0000, // mtv $2, S000
        0xDC00_10E6, // vpfxs [2, y, z, w]
        0xDE00_0055, // vpfxd [0:1, 0:1, 0:1, 0:1]
        0xD000_0000, // vmov.s S000, S000
        mtc0(2, cop0::TAG_LOW),
        0x40C2_0800,           // ctc0 $2, $1
        compare_zero(2, 0, 2), // bltzl, which is not taken
        ori(6, 0, 7),
        mfc0(7, cop0::COUNT),
        mtic(2),
        ori(8, 0, 1),
        mtic(8),
        HALT,
        ori(9, 0, 9),
        // The registers of the CPU then show the state of the other parts.
        special(0x12, 11, 0, 0, 0), // mflo $11
        special(0x10, 12, 0, 0, 0), // mfhi $12
        0x444D_F800,                // cfc1 $13, $31
        0x486E_0000,                // mfv $14, S000
        0xD021_0004,                // vrndi.s
        0x486F_0004,                // mfv $15
        mfc0(16, cop0::TAG_LOW),
        0x4051_0800, // cfc0 $17, $1
        jump(2, CODE + 27 * 4),
        NOP,
    ]
}

fn start() -> Machine {
    let mut machine = Machine::new(&program()).with_status(STATUS);
    let now = machine.cop0(cop0::COUNT);
    machine.set_cop0(cop0::COMPARE, now + TIMER_STEPS);
    machine.store(crate::machine::HANDLER, mfc0(10, cop0::EPC));
    machine.store(crate::machine::HANDLER + 4, mtc0(0, cop0::COMPARE));
    machine.store(crate::machine::HANDLER + 8, crate::encode::ERET);
    machine
}

#[test]
fn a_cpu_continues_from_each_step() {
    const STEPS: usize = 100;
    let mut expected = start().run(STEPS).cpu;
    for step in 0..STEPS {
        let mut machine = start().run(step);
        machine.cpu = load(&save(&mut machine.cpu)).unwrap();
        let mut result = machine.run(STEPS - step).cpu;
        assert_eq!(registers(&result), registers(&expected), "from step {step}");
        assert_eq!(save(&mut result), save(&mut expected), "from step {step}");
    }
    let end = start().run(STEPS);
    let halt = CODE + 27 * 4;
    assert_eq!(end.cpu.register(10), halt + 4, "the interrupt of the timer");
    assert_eq!(
        end.cpu.register(9),
        9,
        "the CPU did not continue after the halt"
    );
}

/// Changes each byte. The CPU keeps the new value or refuses it, but it never drops it.
#[test]
fn each_byte_of_the_state_is_important() {
    let good = save(&mut start().run(30).cpu);
    for at in 0..good.len() {
        let mut bytes = good.clone();
        bytes[at] ^= 0x41;
        if let Ok(mut cpu) = load(&bytes) {
            assert_eq!(save(&mut cpu), bytes, "byte {at}");
        }
    }
}

#[test]
fn a_load_replaces_each_register() {
    let bytes = save(&mut Cpu::new(Processor::Main));
    let mut section = Section::load("CPU", &bytes);
    let mut cpu = start().run(30).cpu;
    cpu.state(&mut section).unwrap();
    assert_eq!(save(&mut cpu), bytes);
}
