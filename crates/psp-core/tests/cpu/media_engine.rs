//! The differences between the two CPUs. See docs/hardware/media-engine.md.

use psp_core::{
    cpu::{Instruction, StopCause},
    processor::Processor,
};

use crate::{
    encode::NOP,
    machine::{Machine, cop0},
};

const ALL_COPROCESSORS: u32 = 0xF000_0000;

fn machine(program: &[u32]) -> Machine {
    Machine::for_processor(Processor::MediaEngine, program)
}

#[test]
fn the_media_engine_has_the_number_1() {
    let mut machine = machine(&[NOP]);
    assert_eq!(machine.cop0(cop0::CPU_ID), 1);
    machine.cpu.reset();
    assert_eq!(machine.cop0(cop0::CPU_ID), 1, "after a reset");
}

#[test]
fn the_media_engine_has_no_vfpu() {
    // One instruction for each opcode of the VFPU.
    for opcode in [
        0x12, 0x18, 0x19, 0x1B, 0x32, 0x34, 0x35, 0x36, 0x37, 0x3A, 0x3C, 0x3D, 0x3E, 0x3F,
    ] {
        let word = opcode << 26;
        let mut machine = machine(&[word]).with_status(ALL_COPROCESSORS);
        let stop = machine.cpu.step(&mut machine.bus).unwrap_err();
        assert_eq!(
            stop.cause,
            StopCause::Unknown(Instruction(word)),
            "{opcode:#x}"
        );
    }
}

#[test]
fn a_stop_names_the_media_engine() {
    let mut machine = machine(&[1]);
    let stop = machine.cpu.step(&mut machine.bus).unwrap_err();
    assert_eq!(stop.processor, Processor::MediaEngine);
    let expected = "the Media Engine stopped at 0x88000000: unknown instruction 0x00000001";
    assert_eq!(stop.to_string(), expected);
}
