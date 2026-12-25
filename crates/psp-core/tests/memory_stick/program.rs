//! The program unit, with our own programs. See docs/hardware/memory-stick.md#program-unit.

use crate::{
    CONTROL, DEVICE, GET_INTERRUPT, LINE, NO_ANSWER, PACKET, PARALLEL, READ_REGISTERS, READY,
    SELECT_REGISTERS, STATUS, WRITE_REGISTERS, clear_interrupt, read, receive, select_parallel,
    send, unsupported, with_stick, write,
};
use psp_core::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::MemoryStick,
};

const PROGRAM_CONTROL: u32 = 0x00;
const ADDRESS: u32 = 0x02;
const SETUP: u32 = 0x04;
const RESULT: u32 = 0x08;
const COUNTERS: [u32; 3] = [0x10, 0x12, 0x14];
const WORD: u32 = 0x20;
const PORT_A: u32 = 0x24;
const PORT_B: u32 = 0x28;

const RUN: u32 = 1;
const IS_COMPLETE: u32 = 1 << 2;
const CLEAR: u32 = 1 << 3;
const ENABLE_INTERRUPT: u32 = 1 << 2;

const STOPPED: u32 = 1 << 6;
const PACKET_ERROR: u32 = 1 << 7;

/// Instructions. A packet has one word and its data after it.
const SEND_1_WORD: u32 = 0x2821;
const SEND_2_WORDS: u32 = 0x2C21;
const SEND_PORT_A: u32 = 0x2721;
const SEND_PORT_B: u32 = 0x27A4;
const RECEIVE_BYTE: u32 = 0x24A2;
const RECEIVE_PORT_B: u32 = 0x27A2;
const WAIT_FOR_PACKET: u32 = 0x41B4;
const COMPARE: u32 = 0x8900;
const WAIT_AND_COMPARE_INT: u32 = 0x89B8;
const WAIT_AND_COMPARE_DATA: u32 = 0x88B4;
const COMPARE_DATA: u32 = 0x8800;
const COUNT: [u32; 3] = [0x8460, 0x8560, 0x8640];
const IF_EQUAL: u32 = 0xA080;
const IF_NOT_EQUAL: u32 = 0xA180;
const ALWAYS: u32 = 0xA280;
/// This bit of a packet word tells that the data goes through a port.
const THROUGH_PORT: u32 = 1 << 10;

fn load(controller: &mut MemoryStick, at: u32, program: &[u32]) {
    assert_eq!(write(controller, SETUP, 0x025C), Some(Ok(())));
    assert_eq!(write(controller, ADDRESS, at), Some(Ok(())));
    for &word in program {
        assert_eq!(write(controller, WORD, word), Some(Ok(())));
    }
    assert_eq!(write(controller, ADDRESS, at), Some(Ok(())));
}

fn start(controller: &mut MemoryStick) -> Result<(), Fault> {
    write(controller, PROGRAM_CONTROL, RUN).unwrap()
}

/// Runs a program to its end, and gives the result.
fn run(controller: &mut MemoryStick, program: &[u32]) -> Result<u32, Fault> {
    load(controller, 0, program);
    start(controller)?;
    read(controller, RESULT).unwrap()
}

fn jump(instruction: u32, offset: i32) -> u32 {
    instruction | offset as u32 & 0x7F
}

fn write_port_a(controller: &mut MemoryStick, value: u8) -> Result<(), Fault> {
    let mut memory = Memory::new([0; 0x1000]);
    controller
        .write_narrow(PORT_A, Narrow::Bits8, value.into(), &mut memory)
        .unwrap()
}

fn write_port_b(controller: &mut MemoryStick, value: u32) -> Result<(), Fault> {
    controller.write(PORT_B, value, &mut Memory::new([0; 0x1000]))
}

fn command_registers(controller: &mut MemoryStick) -> Vec<u8> {
    send(controller, SELECT_REGISTERS, &[0x10, 8, 0x10, 8]).unwrap();
    receive(controller, READ_REGISTERS, 8).unwrap()
}

#[test]
fn a_program_stops_with_its_result() {
    for result in [0, 5, 15] {
        let mut controller = MemoryStick::default();
        assert_eq!(run(&mut controller, &[result]), Ok(STOPPED | result));
        let control = read(&mut controller, PROGRAM_CONTROL);
        assert_eq!(control, Some(Ok(IS_COMPLETE)));
    }
}

#[test]
fn the_end_of_a_program_gives_an_interrupt_until_the_driver_clears_it() {
    let mut controller = MemoryStick::default();
    assert_eq!(controller.interrupts(), 0);
    run(&mut controller, &[0]).unwrap();
    assert_eq!(controller.interrupts(), LINE);
    write(&mut controller, SETUP, 0x025C & !ENABLE_INTERRUPT);
    assert_eq!(controller.interrupts(), 0);
    write(&mut controller, SETUP, 0x025C);
    write(&mut controller, PROGRAM_CONTROL, IS_COMPLETE | CLEAR);
    assert_eq!(controller.interrupts(), 0);
    assert_eq!(read(&mut controller, PROGRAM_CONTROL), Some(Ok(0)));
}

#[test]
fn the_control_register_keeps_the_unknown_mode_of_the_driver() {
    let mut controller = MemoryStick::default();
    write(&mut controller, PROGRAM_CONTROL, 0xE0);
    assert_eq!(read(&mut controller, PROGRAM_CONTROL), Some(Ok(0xE0)));
    let fault = unsupported("the program control bits", 0x102);
    let result = write(&mut controller, PROGRAM_CONTROL, 0x1E2);
    assert_eq!(result, Some(Err(fault)));
}

#[test]
fn a_program_can_start_at_each_address() {
    for at in [0, 1, 100, 126] {
        let mut controller = MemoryStick::default();
        load(&mut controller, at, &[0x0308, 3]);
        assert_eq!(start(&mut controller), Ok(()));
        let result = read(&mut controller, RESULT);
        assert_eq!(result, Some(Ok(STOPPED | 3)), "{at}");
    }
    let mut controller = MemoryStick::default();
    let fault = unsupported("the program address", 128);
    assert_eq!(write(&mut controller, ADDRESS, 128), Some(Err(fault)));
}

#[test]
fn a_program_cannot_continue_after_its_memory() {
    let mut controller = MemoryStick::default();
    let fault = unsupported("the program position", 128);
    load(&mut controller, 127, &[0x0308]);
    assert_eq!(start(&mut controller), Err(fault));
    load(&mut controller, 126, &[jump(ALWAYS, 2)]);
    assert_eq!(start(&mut controller), Err(fault));
    load(&mut controller, 126, &[COUNT[0], 0]);
    assert_eq!(start(&mut controller), Err(fault));
    load(&mut controller, 1, &[jump(ALWAYS, -2)]);
    let fault = unsupported("the program position", u32::MAX);
    assert_eq!(start(&mut controller), Err(fault));
}

#[test]
fn a_program_sends_its_own_data() {
    let mut controller = with_stick();
    let program = [
        SEND_2_WORDS,
        SELECT_REGISTERS << 12 | 4,
        0x1008,
        0x1102,
        SEND_1_WORD,
        WRITE_REGISTERS << 12 | 2,
        0xABCD,
        SEND_2_WORDS,
        SELECT_REGISTERS << 12 | 4,
        0x1008,
        0x1701,
        SEND_1_WORD,
        WRITE_REGISTERS << 12 | 1,
        0xEF00,
        0,
    ];
    assert_eq!(run(&mut controller, &program), Ok(STOPPED));
    let bytes = command_registers(&mut controller);
    assert_eq!(bytes, [0x80, 0xAB, 0xCD, 0, 0, 0, 0, 0xEF]);
}

#[test]
fn a_program_compares_the_byte_of_a_packet() {
    let compare = |instructions: &[u32], value, mask| {
        let mut controller = with_stick();
        send(&mut controller, SELECT_REGISTERS, &[4, 1, 0, 0]).unwrap();
        let packet = [RECEIVE_BYTE, READ_REGISTERS << 12 | 1];
        let end = [value, mask, jump(IF_EQUAL, 2), 7, 8];
        run(&mut controller, &[&packet, instructions, &end].concat())
    };
    // The register has the value 1, and it goes to bits 8 to 15.
    for instructions in [
        &[WAIT_FOR_PACKET, COMPARE][..],
        &[WAIT_AND_COMPARE_DATA],
        &[WAIT_FOR_PACKET, COMPARE_DATA],
    ] {
        assert_eq!(compare(instructions, 0x0100, 0x00FF), Ok(STOPPED | 8));
        assert_eq!(compare(instructions, 0x0300, 0x00FF), Ok(STOPPED | 7));
        assert_eq!(compare(instructions, 0x0300, 0xFEFF), Ok(STOPPED | 8));
        assert_eq!(compare(instructions, 0x0000, 0xFEFF), Ok(STOPPED | 7));
    }
}

#[test]
fn a_program_compares_the_int_of_the_stick() {
    for (value, mask, result) in [
        (8, 0xFFF0, 8),
        (1, 0xFFF0, 7),
        (1, 0xFFF6, 7),
        (0, 0xFFF8, 8),
    ] {
        let mut controller = with_stick();
        select_parallel(&mut controller);
        let end = [jump(IF_NOT_EQUAL, 2), 8, 7];
        let program = [&[WAIT_AND_COMPARE_INT, value, mask][..], &end].concat();
        let actual = run(&mut controller, &program);
        assert_eq!(actual, Ok(STOPPED | result), "{value} {mask:#x}");
    }
}

/// The program would wait for its time limit, but we do not know this time.
#[test]
fn a_wait_for_an_int_that_does_not_come_is_a_fault() {
    let program = [WAIT_AND_COMPARE_INT, 0, 0xFFFF, 0];
    let fault = unsupported("a wait for an INT that does not come", 0);
    assert_eq!(run(&mut MemoryStick::default(), &program), Err(fault));
    assert_eq!(run(&mut with_stick(), &program), Err(fault));
}

#[test]
fn a_program_counts_its_loops() {
    let cases = [
        (0, 3, 0, 0),
        (1, 1, 0, 0),
        (1, 0, 0xFFFE, 0xFFFE),
        (2, 5, 8, 8),
    ];
    for (index, first, last, end) in cases {
        let mut controller = MemoryStick::default();
        write(&mut controller, COUNTERS[index], first);
        let program = [COUNT[index], last, jump(IF_NOT_EQUAL, -2), 0];
        assert_eq!(run(&mut controller, &program), Ok(STOPPED));
        for (other, &offset) in COUNTERS.iter().enumerate() {
            let expected = if other == index { end } else { 0 };
            assert_eq!(read(&mut controller, offset), Some(Ok(expected)));
        }
    }
}

#[test]
fn a_program_without_an_end_is_a_fault() {
    let fault = unsupported("a program without an end at", 0);
    let program = [jump(ALWAYS, 0)];
    assert_eq!(run(&mut MemoryStick::default(), &program), Err(fault));
}

#[test]
fn a_program_sends_the_bytes_of_port_a() {
    let program = [SEND_PORT_A, WRITE_REGISTERS << 12 | THROUGH_PORT | 7, 4];
    for bytes_before_start in [7, 3, 0] {
        let mut controller = with_stick();
        send(&mut controller, SELECT_REGISTERS, &[4, 4, 0x11, 7]).unwrap();
        load(&mut controller, 0, &program);
        for byte in 1..=bytes_before_start {
            write_port_a(&mut controller, byte).unwrap();
        }
        start(&mut controller).unwrap();
        for byte in bytes_before_start + 1..=7 {
            assert_eq!(read(&mut controller, PROGRAM_CONTROL), Some(Ok(RUN)));
            write_port_a(&mut controller, byte).unwrap();
        }
        assert_eq!(read(&mut controller, RESULT), Some(Ok(STOPPED | 4)));
        assert_eq!(
            command_registers(&mut controller),
            [0x80, 1, 2, 3, 4, 5, 6, 7]
        );
    }
}

#[test]
fn port_a_has_a_limit() {
    let mut controller = MemoryStick::default();
    for byte in 0..8 {
        assert_eq!(write_port_a(&mut controller, byte), Ok(()));
    }
    let fault = unsupported("more bytes in port A", 9);
    assert_eq!(write_port_a(&mut controller, 9), Err(fault));
}

#[test]
fn a_program_waits_for_the_words_of_port_b() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[0x10, 8, 0x10, 8]).unwrap();
    clear_interrupt(&mut controller);
    let program = [
        SEND_PORT_B,
        WRITE_REGISTERS << 12 | THROUGH_PORT | 8,
        RECEIVE_PORT_B,
        READ_REGISTERS << 12 | THROUGH_PORT | 8,
        2,
    ];
    load(&mut controller, 0, &program);
    start(&mut controller).unwrap();
    assert_eq!(write_port_b(&mut controller, 0x0302_0180), Ok(()));
    assert!(controller.read(PORT_B).is_err());
    assert_eq!(write_port_b(&mut controller, 0x0706_0504), Ok(()));
    assert!(write_port_b(&mut controller, 0).is_err());
    assert_eq!(controller.read(PORT_B), Ok(0x0302_0180));
    assert_eq!(read(&mut controller, PROGRAM_CONTROL), Some(Ok(RUN)));
    assert_eq!(controller.interrupts(), 0);
    assert_eq!(controller.read(PORT_B), Ok(0x0706_0504));
    assert_eq!(read(&mut controller, RESULT), Some(Ok(STOPPED | 2)));
    assert_eq!(controller.interrupts(), LINE);
}

#[test]
fn an_access_to_port_b_without_a_packet_is_a_fault() {
    let mut controller = MemoryStick::default();
    let fault = unsupported("data without a program that needs it", 6);
    assert_eq!(write_port_b(&mut controller, 6), Err(fault));
    let fault = Fault::Register {
        device: DEVICE,
        offset: PORT_B,
    };
    assert_eq!(controller.read(PORT_B), Err(fault));
}

#[test]
fn a_program_without_a_stick_stops_at_its_first_packet() {
    for packet in [
        &[RECEIVE_BYTE, GET_INTERRUPT << 12 | 1][..],
        &[SEND_1_WORD, WRITE_REGISTERS << 12 | 1, 0],
    ] {
        let mut controller = MemoryStick::default();
        let program = [packet, &[3]].concat();
        assert_eq!(run(&mut controller, &program), Ok(PACKET_ERROR));
        let status = read(&mut controller, STATUS);
        assert_eq!(status, Some(Ok(READY | NO_ANSWER)));
        assert_eq!(controller.interrupts(), LINE);
        assert_eq!(run(&mut controller, &[3]), Ok(STOPPED | 3));
    }
}

/// A program must not wait without an end for a stick that is not there.
#[test]
fn a_program_stops_if_the_user_removes_the_stick() {
    let mut controller = with_running_program();
    controller.remove();
    assert_eq!(controller.dma_requests(), 1 << 1);
    for _ in 0..2 {
        assert_eq!(write_port_b(&mut controller, 0), Ok(()));
    }
    assert_eq!(read(&mut controller, RESULT), Some(Ok(PACKET_ERROR)));
    assert_eq!(controller.interrupts(), LINE);
    assert_eq!(controller.dma_requests(), 0);
}

/// The words of a packet that is complete stay in the FIFO.
#[test]
fn a_program_reads_its_packet_after_the_removal_and_then_stops() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[0x10, 8, 0x10, 8]).unwrap();
    clear_interrupt(&mut controller);
    let packet = READ_REGISTERS << 12 | THROUGH_PORT | 8;
    let program = [RECEIVE_PORT_B, packet, RECEIVE_PORT_B, packet, 0];
    load(&mut controller, 0, &program);
    start(&mut controller).unwrap();
    controller.remove();
    for _ in 0..2 {
        assert!(controller.read(PORT_B).is_ok());
    }
    assert_eq!(read(&mut controller, RESULT), Some(Ok(PACKET_ERROR)));
    assert_eq!(controller.interrupts(), LINE);
}

#[test]
fn an_unknown_program_word_is_a_fault_that_shows_it() {
    for word in [
        0x0010, 0x0100, 0x0200, 0x0400, 0x4100, 0x41B8, 0x4500, 0x6450, 0x8000, 0x8461, 0x8660,
        0x8700, 0x88B8, 0x89B4, 0x8A00, 0x8BB4, 0xA00D, 0xA20D, 0xA380, 0xC000, 0xFFFF,
    ] {
        let fault = unsupported("the program word", word);
        let result = run(&mut with_stick(), &[word, 0, 0]);
        assert_eq!(result, Err(fault), "{word:#06x}");
    }
}

#[test]
fn an_unknown_packet_word_is_a_fault_that_shows_it() {
    let select = SELECT_REGISTERS << 12 | 4;
    let get = GET_INTERRUPT << 12 | 1;
    for (word, packet) in [
        // No packet word, and too few or too many data words.
        (0x2021, select),
        (0x2421, select),
        (0x2821, select),
        (0x3021, select),
        (0x28A1, get),
        // The unknown bits.
        (0x24A0, get),
        (0x24A3, get),
        (0x24A8, get),
        (0x24B2, get),
        (0x24E2, get),
        (0x2482, get),
        // The unknown sources, and a port without its bit in the packet.
        (0x2D21, select),
        (0x2E21, select),
        (0x25A2, get),
        (0x2721, select),
        // Data from the stick through port A, or without a port.
        (0x2722, get | THROUGH_PORT),
        (0x24A2, READ_REGISTERS << 12 | 2),
        // The unused bits of a port that needs more words, or an incomplete unit.
        (0x2B21, select | THROUGH_PORT),
        (0x27A4, select | THROUGH_PORT),
    ] {
        let fault = unsupported("the program word", word);
        let result = run(&mut with_stick(), &[word, packet, 0, 0, 0, 0]);
        assert_eq!(result, Err(fault), "{word:#06x} {packet:#06x}");
    }
    let program = [0x24A2, 0x5001];
    let fault = unsupported("the packet code", 5);
    assert_eq!(run(&mut with_stick(), &program), Err(fault));
}

/// A program that waits for port B.
fn with_running_program() -> MemoryStick {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[0x10, 8, 0x10, 8]).unwrap();
    clear_interrupt(&mut controller);
    let program = [SEND_PORT_B, WRITE_REGISTERS << 12 | THROUGH_PORT | 8, 0];
    load(&mut controller, 0, &program);
    start(&mut controller).unwrap();
    controller
}

#[test]
fn a_running_program_has_the_controller() {
    for (offset, what) in [
        (ADDRESS, "a register write during a program"),
        (WORD, "a register write during a program"),
        (COUNTERS[0], "a register write during a program"),
        (PROGRAM_CONTROL, "the stop of a program"),
        (PACKET, "a packet during a program"),
    ] {
        let mut controller = with_running_program();
        let value = if offset == PACKET { 0x7001 } else { 0 };
        let result = write(&mut controller, offset, value);
        assert_eq!(result, Some(Err(unsupported(what, value))), "{offset:#x}");
    }
    let mut controller = with_running_program();
    assert_eq!(start(&mut controller), Ok(()), "it does not start again");
    assert_eq!(write_port_b(&mut controller, 0x80), Ok(()));
}

#[test]
fn a_program_during_a_packet_is_a_fault() {
    let mut controller = with_stick();
    write(&mut controller, PACKET, 0x8004);
    load(&mut controller, 0, &[0]);
    let fault = unsupported("a program during a packet", 1);
    assert_eq!(start(&mut controller), Err(fault));
}

#[test]
fn a_reset_stops_the_program() {
    let mut controller = with_running_program();
    assert_eq!(write(&mut controller, SETUP, 1), Some(Ok(())));
    assert_eq!(read(&mut controller, PROGRAM_CONTROL), Some(Ok(0)));
    assert_eq!(run(&mut controller, &[9]), Ok(STOPPED | 9));
    write(&mut controller, SETUP, 1);
    write(&mut controller, SETUP, 0x025C);
    assert_eq!(read(&mut controller, RESULT), Some(Ok(0)));
    assert_eq!(controller.interrupts(), 0);
}

#[test]
fn a_program_uses_the_mode_of_the_controller() {
    let mut controller = with_stick();
    write(&mut controller, CONTROL, PARALLEL);
    let packet = GET_INTERRUPT << 12 | 1;
    let fault = unsupported("a packet in a different mode than the stick", packet);
    let result = run(&mut controller, &[RECEIVE_BYTE, packet, 0]);
    assert_eq!(result, Err(fault));
}

/// Device 1 of the DMA controller. See docs/hardware/memory-stick.md#dma
const DMA_REQUEST: u32 = 1 << 1;

#[test]
fn a_program_requests_dma_while_a_packet_uses_port_b() {
    let mut controller = with_running_program();
    assert_eq!(controller.dma_requests(), DMA_REQUEST);
    write_port_b(&mut controller, 0x80).unwrap();
    assert_eq!(controller.dma_requests(), DMA_REQUEST);
    write_port_b(&mut controller, 0).unwrap();
    assert_eq!(controller.dma_requests(), 0);
}

#[test]
fn a_program_that_waits_for_port_a_requests_no_dma() {
    let mut controller = with_stick();
    let program = [SEND_PORT_A, WRITE_REGISTERS << 12 | THROUGH_PORT | 7, 0];
    load(&mut controller, 0, &program);
    start(&mut controller).unwrap();
    assert_eq!(controller.dma_requests(), 0);
}
