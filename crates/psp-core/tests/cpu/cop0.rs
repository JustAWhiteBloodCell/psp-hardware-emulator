use psp_core::{
    address::VirtAddr,
    cpu::{Instruction, StopCause},
};

use crate::{
    encode::{HALT, NOP, immediate, mfc0, mfic, mtc0, mtic},
    machine::{CODE, DATA, Machine, cop0},
};

#[test]
fn the_registers_after_power_on() {
    let mut machine = Machine::new(&[NOP]);
    assert_eq!(machine.cop0(cop0::STATUS), 0x0040_0004, "BEV and ERL");
    // Each cache has 16 KiB.
    assert_eq!(machine.cop0(cop0::CONFIG), 2 << 9 | 2 << 6);
    assert_eq!(machine.cop0(cop0::CPU_ID), 0, "the main CPU");
    assert_eq!(machine.cop0(24), 0, "no second-level cache");
    assert_eq!(machine.cop0(15), 0, "a guess for the version of the CPU");
}

/// The kernel of 6.61 does this before it starts again.
#[test]
fn a_program_can_switch_off_the_absent_second_level_cache() {
    let mut machine = Machine::new(&[mtc0(0, 24)]).run(1);
    assert_eq!(machine.cop0(24), 0);

    let instruction = mtc0(2, 24);
    let unknown = StopCause::Unknown(Instruction(instruction));
    let mut machine = Machine::new(&[instruction]).with(&[(2, 1)]);
    assert_eq!(machine.stop(), unknown, "we have no such cache");
}

/// See docs/hardware/cpu.md#reset
#[test]
fn a_reset_keeps_the_registers() {
    let registers: Vec<_> = (1..32).map(|number| (number, number as u32 * 3)).collect();
    // mthi $5; mtlo $6; mfhi $7; mflo $8
    let program = [0x00A0_0011, 0x00C0_0013, 0x0000_3810, 0x0000_4012];
    let mut machine = Machine::new(&program).with(&registers).run(2);
    machine.cpu.reset();
    for (number, value) in registers {
        assert_eq!(machine.cpu.register(number), value, "{number}");
    }
    machine.cpu.set_pc(VirtAddr(CODE + 8));
    let machine = machine.run(2);
    assert_eq!((machine.cpu.register(7), machine.cpu.register(8)), (15, 18));
}

#[test]
fn a_reset_changes_only_two_registers_of_cop0() {
    let kept = [
        cop0::COMPARE,
        cop0::EPC,
        cop0::EBASE,
        cop0::TAG_LOW,
        cop0::TAG_HIGH,
    ];
    // A branch and its delay slot.
    let mut machine = Machine::new(&[NOP, 0x1000_0005, NOP]);
    for register in kept {
        machine.set_cop0(register, 0x6000_0000);
    }
    machine.set_cop0(cop0::STATUS, 0x3020_FF13);
    let mut machine = machine.run(2);
    machine.cpu.reset();
    for register in kept {
        assert_eq!(machine.cop0(register), 0x6000_0000, "{register}");
    }
    // BEV, SR and ERL are 1, and TS is 0.
    assert_eq!(machine.cop0(cop0::STATUS), 0x3050_FF17);
    assert_eq!(machine.cop0(cop0::ERROR_EPC), CODE + 4, "the branch");
}

#[test]
fn a_reset_ends_a_halt() {
    let mut machine = Machine::new(&[HALT]).run(2);
    assert_eq!(machine.cpu.pc(), VirtAddr(CODE + 4));
    machine.cpu.reset();
    machine.cpu.set_pc(VirtAddr(CODE + 4));
    assert_eq!(machine.run(1).cpu.pc(), VirtAddr(CODE + 8));
}

#[test]
fn a_program_can_write_these_registers() {
    let registers = [
        cop0::COMPARE,
        cop0::STATUS,
        cop0::EPC,
        cop0::EBASE,
        cop0::TAG_LOW,
        cop0::TAG_HIGH,
        cop0::ERROR_EPC,
    ];
    for register in registers {
        let mut machine = Machine::new(&[NOP]);
        machine.set_cop0(register, 0x6000_0000);
        assert_eq!(machine.cop0(register), 0x6000_0000, "{register}");
    }
}

#[test]
fn a_program_can_only_write_the_software_interrupts_in_the_cause() {
    let mut machine = Machine::new(&[NOP]);
    machine.set_cop0(cop0::CAUSE, 0xFFFF_FFFF);
    assert_eq!(machine.cop0(cop0::CAUSE), 0x0300);
}

#[test]
fn an_unknown_register_stops_the_machine() {
    for instruction in [
        mfc0(1, 0),
        mfc0(1, 10),
        mtc0(1, 7),
        mtc0(1, 16),
        mtc0(1, 15),
    ] {
        let unknown = StopCause::Unknown(Instruction(instruction));
        assert_eq!(Machine::new(&[instruction]).stop(), unknown);
    }
}

#[test]
fn the_32_control_registers_keep_their_values() {
    let ctc0 = |register: u32| 0x40C0_0000 | 1 << 16 | register << 11;
    let cfc0 = |register: u32| 0x4040_0000 | 2 << 16 | register << 11;
    let mut machine = Machine::new(&[NOP]);
    for register in 0..32 {
        let program = [ctc0(register), cfc0(register)];
        machine = Machine::new(&program)
            .with(&[(1, 0x1234 + register)])
            .run(2);
        assert_eq!(machine.cpu.register(2), 0x1234 + register);
    }
    assert_eq!(
        machine.cop0(cop0::STATUS),
        0x0040_0004,
        "a different register"
    );
}

#[test]
fn the_interrupt_switch() {
    let program = [mfic(2), mtic(1), mfic(3), mtic(0), mfic(4)];
    let machine = Machine::new(&program)
        .with(&[(1, 1), (2, 9), (4, 9)])
        .run(5);
    let values = [2, 3, 4].map(|register| machine.cpu.register(register));
    assert_eq!(values, [0, 1, 0]);
}

#[test]
fn the_interrupt_switch_is_a_status_bit() {
    let program = [
        mtc0(1, cop0::STATUS),
        mfic(2),
        mtic(0),
        mfc0(3, cop0::STATUS),
        mtic(1),
        mfc0(4, cop0::STATUS),
    ];
    let machine = Machine::new(&program).with(&[(1, 0x401)]).run(6);
    let values = [2, 3, 4].map(|register| machine.cpu.register(register));
    assert_eq!(values, [1, 0x400, 0x401]);
}

#[test]
fn count_increases_with_each_instruction() {
    let mut machine = Machine::new(&[mtc0(0, cop0::COUNT), NOP, NOP, mfc0(2, cop0::COUNT)]);
    machine = machine.run(4);
    assert_eq!(machine.cpu.register(2), 3);
}

#[test]
fn sync_and_the_known_cache_operations_have_no_effect() {
    let operations = [
        1, 3, 4, 8, 0x0A, 0x11, 0x13, 0x14, 0x18, 0x19, 0x1A, 0x1B, 0x1E,
    ];
    for operation in operations {
        let program = [immediate(0x2F, operation, 2, 0), 0x0F];
        let mut machine = Machine::new(&program).with(&[(2, DATA)]);
        machine.store(DATA, 5);
        machine = machine.run(2);
        assert_eq!(machine.load(DATA), 5, "{operation:#x}");
    }
}

#[test]
fn a_cache_line_is_never_valid() {
    for operation in [0, 2, 0x10, 0x12] {
        let mut machine = Machine::new(&[immediate(0x2F, operation, 0, 0)]);
        machine.set_cop0(cop0::TAG_LOW, 5);
        machine.set_cop0(cop0::TAG_HIGH, 5);
        machine = machine.run(1);
        assert_eq!(machine.cop0(cop0::TAG_LOW), 0, "{operation:#x}");
        assert_eq!(machine.cop0(cop0::TAG_HIGH), 0, "{operation:#x}");
    }
}

#[test]
fn an_unknown_cache_operation_stops_the_machine() {
    let instruction = immediate(0x2F, 0x1F, 0, 0);
    let unknown = StopCause::Unknown(Instruction(instruction));
    assert_eq!(Machine::new(&[instruction]).stop(), unknown);
}
