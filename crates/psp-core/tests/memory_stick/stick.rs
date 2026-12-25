//! The registers of the stick. See docs/hardware/memory-stick-media.md.

use crate::{
    CONTROL, FIFO, GET_INTERRUPT, LINE, MOVES_DATA, NO_ANSWER, PACKET, PARALLEL, READ_REGISTERS,
    READY, SELECT_REGISTERS, SERIAL, STATUS, WRITE_REGISTERS, read, receive, select_parallel, send,
    unsupported, with_stick, write,
};
use psp_core::{device::Device, memory::Memory};

const COMPLETE: u8 = 1 << 7;
const HAS_INTERRUPT: u32 = 1 << 13;
/// The same bit as `COMPLETE`, in the status of the controller.
const STATUS_COMPLETE: u32 = 1 << 3;

#[test]
fn the_stick_is_a_memory_stick_pro_for_storage() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[4, 4, 0, 0]).unwrap();
    let bytes = receive(&mut controller, READ_REGISTERS, 4).unwrap();
    assert_eq!(bytes, [1, 1, 0, 0, 0, 0, 0, 0]);
}

/// The driver waits for it before it reads the attributes.
#[test]
fn a_new_stick_tells_that_it_is_ready() {
    let mut controller = with_stick();
    for _ in 0..2 {
        let bytes = receive(&mut controller, GET_INTERRUPT, 1).unwrap();
        assert_eq!(bytes[0], COMPLETE);
    }
    send(&mut controller, SELECT_REGISTERS, &[1, 3, 0, 0]).unwrap();
    let bytes = receive(&mut controller, READ_REGISTERS, 3).unwrap();
    assert_eq!(bytes[..3], [COMPLETE, 0, 0]);
}

/// The driver of 1.50 reads them in one packet, and it selects 15 registers for writes.
#[test]
fn the_driver_can_read_all_registers_of_the_state_together() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[0, 8, 0x10, 15]).unwrap();
    let bytes = receive(&mut controller, READ_REGISTERS, 8);
    assert_eq!(bytes, Ok(vec![0, 0x80, 0, 0, 1, 1, 0, 0]));
}

#[test]
fn the_stick_keeps_the_registers_of_a_command() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[0x10, 8, 0x11, 7]).unwrap();
    send(&mut controller, WRITE_REGISTERS, &[1, 2, 3, 4, 5, 6, 7]).unwrap();
    let bytes = receive(&mut controller, READ_REGISTERS, 8).unwrap();
    assert_eq!(bytes, [0x80, 1, 2, 3, 4, 5, 6, 7]);
}

#[test]
fn a_packet_from_the_stick_ends_after_the_cpu_reads_all_data() {
    let mut controller = with_stick();
    write(&mut controller, PACKET, GET_INTERRUPT << 12 | 1);
    let mut status = || read(&mut controller, STATUS).unwrap().unwrap();
    assert_eq!(status(), HAS_INTERRUPT | MOVES_DATA);
    assert_eq!(controller.interrupts(), 0);
    assert_eq!(controller.read(FIFO), Ok(COMPLETE.into()));
    assert_eq!(controller.interrupts(), 0);
    assert_eq!(controller.read(FIFO), Ok(0));
    assert_eq!(controller.interrupts(), LINE);
    let status = read(&mut controller, STATUS);
    assert_eq!(status, Some(Ok(HAS_INTERRUPT | READY)));
}

#[test]
fn a_packet_to_the_stick_has_no_error() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[4, 4, 0, 0]).unwrap();
    let status = read(&mut controller, STATUS).unwrap().unwrap();
    assert_eq!(status & (READY | NO_ANSWER), READY);
    assert_eq!(controller.interrupts(), LINE);
}

#[test]
fn the_status_has_the_int_bits_only_in_parallel_mode() {
    let mut controller = with_stick();
    let status = read(&mut controller, STATUS);
    assert_eq!(status, Some(Ok(HAS_INTERRUPT | READY)));
    select_parallel(&mut controller);
    let status = read(&mut controller, STATUS);
    let expected = HAS_INTERRUPT | READY | STATUS_COMPLETE;
    assert_eq!(status, Some(Ok(expected)));
}

#[test]
fn the_two_sides_must_have_the_same_mode() {
    let mut controller = with_stick();
    let packet = GET_INTERRUPT << 12 | 1;
    let fault = unsupported("a packet in a different mode than the stick", packet);
    write(&mut controller, CONTROL, PARALLEL);
    assert_eq!(write(&mut controller, PACKET, packet), Some(Err(fault)));
    write(&mut controller, CONTROL, SERIAL);
    select_parallel(&mut controller);
    write(&mut controller, CONTROL, SERIAL);
    assert_eq!(write(&mut controller, PACKET, packet), Some(Err(fault)));
}

#[test]
fn an_unknown_register_of_the_stick_is_a_fault() {
    for (window, first_bad) in [
        ([0x07, 2, 0x10, 1], 0x08),
        ([0x10, 9, 0x10, 1], 0x18),
        ([0xFF, 2, 0x10, 1], 0xFF),
    ] {
        let mut controller = with_stick();
        send(&mut controller, SELECT_REGISTERS, &window).unwrap();
        let fault = unsupported("a read of the stick register", first_bad);
        let result = receive(&mut controller, READ_REGISTERS, window[1].into());
        assert_eq!(result, Err(fault), "{window:?}");
    }
    for (window, first_bad) in [
        ([4, 4, 0x0F, 1], 0x0F),
        ([4, 4, 0x17, 2], 0x18),
        ([4, 4, 0xFF, 2], 0xFF),
    ] {
        let mut controller = with_stick();
        send(&mut controller, SELECT_REGISTERS, &window).unwrap();
        let fault = unsupported("a write to the stick register", first_bad);
        let data = vec![0; window[3].into()];
        let result = send(&mut controller, WRITE_REGISTERS, &data);
        assert_eq!(result, Err(fault), "{window:?}");
    }
}

#[test]
fn an_unknown_mode_of_the_stick_is_a_fault() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[4, 4, 0x10, 1]).unwrap();
    let fault = unsupported("the mode of the stick", 0x40);
    assert_eq!(send(&mut controller, WRITE_REGISTERS, &[0x40]), Err(fault));
}

#[test]
fn a_packet_with_an_incorrect_size_is_a_fault() {
    let mut controller = with_stick();
    send(&mut controller, SELECT_REGISTERS, &[4, 4, 0x10, 2]).unwrap();
    for (code, size) in [(READ_REGISTERS, 3), (READ_REGISTERS, 5), (GET_INTERRUPT, 2)] {
        let fault = unsupported("a packet with the size", size);
        assert_eq!(receive(&mut controller, code, size), Err(fault), "{code}");
    }
    for (code, size) in [
        (SELECT_REGISTERS, 3),
        (SELECT_REGISTERS, 5),
        (WRITE_REGISTERS, 1),
    ] {
        let mut controller = with_stick();
        send(&mut controller, SELECT_REGISTERS, &[4, 4, 0x10, 2]).unwrap();
        let fault = unsupported("a packet with the size", size);
        let data = vec![0; size as usize];
        assert_eq!(send(&mut controller, code, &data), Err(fault), "{code}");
    }
}

/// These packets are for a later part of the emulator.
#[test]
fn a_packet_that_the_stick_does_not_know_is_a_fault() {
    let mut controller = with_stick();
    for (code, size) in [(1, 4), (3, 32)] {
        let fault = unsupported("a packet to the stick with the code", code);
        assert_eq!(receive(&mut controller, code, size), Err(fault));
    }
    let fault = unsupported("a packet to the stick with the code", 12);
    assert_eq!(send(&mut controller, 12, &[0; 32]), Err(fault));
}

/// See docs/hardware/memory-stick.md#registers
#[test]
fn the_fifo_requests_dma_only_for_the_selected_packet() {
    let mut memory = Memory::new([0; 0x1000]);
    for (selected, requests) in [(0, 0), (0x1_0080, 1 << 1), (0x1_0010, 0)] {
        let mut controller = with_stick();
        assert_eq!(controller.write(0x40, selected, &mut memory), Ok(()));
        assert_eq!(controller.dma_requests(), 0);
        write(&mut controller, PACKET, GET_INTERRUPT << 12 | 1);
        assert_eq!(controller.dma_requests(), requests, "{selected:#x}");
        controller.read(FIFO).unwrap();
        controller.read(FIFO).unwrap();
        assert_eq!(controller.dma_requests(), 0);
    }
}

#[test]
fn an_unknown_dma_request_is_a_fault() {
    let mut memory = Memory::new([0; 0x1000]);
    // No enable bit, no packet, two packets, an unknown packet and an unknown bit.
    for value in [0x80, 0x1_0000, 0x1_0090, 0x1_0020, 0x3_0080] {
        let mut controller = with_stick();
        let fault = unsupported("the DMA request", value);
        let result = controller.write(0x40, value, &mut memory);
        assert_eq!(result, Err(fault), "{value:#x}");
    }
}
