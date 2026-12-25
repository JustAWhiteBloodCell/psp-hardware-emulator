//! The Memory Stick controller and the stick.

mod attributes;
mod connection;
mod controller;
mod format;
mod interface_1;
mod program;
mod stick;
mod storage;
mod transfers;

use crate::storage::Sectors;
use psp_core::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::{MemoryStick, Stick, Storage},
};

const DEVICE: &str = "Memory Stick controller";
const PACKET: u32 = 0x30;
const FIFO: u32 = 0x34;
const STATUS: u32 = 0x38;
const CONTROL: u32 = 0x3C;

/// The controller can start a packet.
const READY: u32 = 1 << 12 | 1 << 5;
/// The controller waits for the CPU to move data.
const MOVES_DATA: u32 = 1 << 14 | 1 << 5;
const NO_ANSWER: u32 = 1 << 8;
const LINE: u64 = 1 << 7;

fn read(controller: &mut MemoryStick, offset: u32) -> Option<Result<u32, Fault>> {
    controller.read_narrow(offset, Narrow::Bits16)
}

fn write(controller: &mut MemoryStick, offset: u32, value: u32) -> Option<Result<(), Fault>> {
    let mut memory = Memory::new([0; 0x1000]);
    controller.write_narrow(offset, Narrow::Bits16, value, &mut memory)
}

fn send_word(controller: &mut MemoryStick, value: u32) -> Result<(), Fault> {
    controller.write(FIFO, value, &mut Memory::new([0; 0x1000]))
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

const SERIAL: u32 = 0x6017;
const PARALLEL: u32 = 0x2007;

const READ_REGISTERS: u32 = 4;
const GET_INTERRUPT: u32 = 7;
const SELECT_REGISTERS: u32 = 8;
const WRITE_REGISTERS: u32 = 11;

/// The controller after the start, with a new stick.
fn with_stick() -> MemoryStick {
    with_storage(Sectors::new(8))
}

fn with_storage(storage: impl Storage + 'static) -> MemoryStick {
    let mut controller = MemoryStick::default();
    controller.insert(Stick::new(Box::new(storage)));
    controller.switch_on();
    assert_eq!(write(&mut controller, CONTROL, SERIAL), Some(Ok(())));
    controller
}

/// The driver does this after each packet.
fn clear_interrupt(controller: &mut MemoryStick) {
    let control = read(controller, CONTROL).unwrap().unwrap();
    let result = write(controller, CONTROL, control | 1 << 11);
    assert_eq!(result, Some(Ok(())));
}

fn select_parallel(controller: &mut MemoryStick) {
    send(controller, SELECT_REGISTERS, &[1, 1, 0x10, 1]).unwrap();
    send(controller, WRITE_REGISTERS, &[0]).unwrap();
    assert_eq!(write(controller, CONTROL, PARALLEL), Some(Ok(())));
}

/// Sends a packet through the FIFO, as the driver does it.
fn send(controller: &mut MemoryStick, code: u32, data: &[u8]) -> Result<(), Fault> {
    write(controller, PACKET, code << 12 | data.len() as u32).unwrap()?;
    let mut padded = data.to_vec();
    padded.resize(data.len().next_multiple_of(8), 0);
    let (words, _) = padded.as_chunks();
    words
        .iter()
        .try_for_each(|word| send_word(controller, u32::from_le_bytes(*word)))
}

/// The result has all bytes that go through the FIFO.
fn receive(controller: &mut MemoryStick, code: u32, size: u32) -> Result<Vec<u8>, Fault> {
    write(controller, PACKET, code << 12 | size).unwrap()?;
    let mut bytes = Vec::new();
    for _ in 0..size.next_multiple_of(8) / 4 {
        bytes.extend(controller.read(FIFO)?.to_le_bytes());
    }
    Ok(bytes)
}
