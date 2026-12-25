//! The Memory Stick controller and the stick.

mod controller;

use psp_core::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::MemoryStick,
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
