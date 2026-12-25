//! The differences between the two CPUs. See docs/hardware/media-engine.md.

use psp_core::{
    cpu::{Instruction, StopCause},
    fault::Fault,
    processor::Processor,
};

use crate::{
    encode::NOP,
    machine::{Machine, cop0},
};

/// `mtvme` with register 2. The low 16 bits are the number of the video register.
const TO_VIDEO: u32 = 0xB0E2_0000;
/// `mfvme` with register 2.
const FROM_VIDEO: u32 = 0x68E2_0000;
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

#[test]
fn the_media_engine_resets_the_video_unit() {
    for value in [1, 0] {
        let mut machine = machine(&[TO_VIDEO]);
        machine.cpu.set_register(2, value);
        machine.cpu.step(&mut machine.bus).unwrap();
    }
}

#[test]
fn an_unknown_video_register_stops_the_media_engine() {
    let register = |offset| Fault::Register {
        device: "video unit",
        offset,
    };
    let value = Fault::Unsupported {
        device: "video unit",
        what: "the reset value",
        value: 2,
    };
    for (word, fault) in [
        (TO_VIDEO, value),
        (TO_VIDEO | 0x400, register(0x400)),
        (FROM_VIDEO, register(0)),
        (FROM_VIDEO | 2, register(2)),
    ] {
        let mut machine = machine(&[word]);
        machine.cpu.set_register(2, 2);
        let stop = machine.cpu.step(&mut machine.bus).unwrap_err();
        assert_eq!(stop.cause, StopCause::Fault(fault), "{word:#x}");
    }
}

#[test]
fn only_the_media_engine_has_the_video_instructions() {
    let other_base = 1 << 21;
    for (processor, word) in [
        (Processor::Main, TO_VIDEO),
        (Processor::Main, FROM_VIDEO),
        (Processor::MediaEngine, TO_VIDEO ^ other_base),
        (Processor::MediaEngine, FROM_VIDEO ^ other_base),
    ] {
        let mut machine = Machine::for_processor(processor, &[word]);
        let stop = machine.cpu.step(&mut machine.bus).unwrap_err();
        assert_eq!(stop.cause, StopCause::Unknown(Instruction(word)));
    }
}
