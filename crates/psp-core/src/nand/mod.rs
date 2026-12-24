//! The NAND and its controller. See docs/hardware/nand.md.

mod controller;
mod image;

use crate::{address::PhysAddr, bus::Bus, device::Device, fault::Fault, memory::Memory};
use controller::Controller;
pub use image::{IMAGE_SIZE, NandImage, PAGE_SIZE};
use std::{cell::RefCell, rc::Rc};

const REGISTERS: PhysAddr = PhysAddr(0x1D10_1000);
const REGISTERS_SIZE: u32 = 0x400;
const BUFFERS: PhysAddr = PhysAddr(0x1FF0_0000);
const BUFFERS_SIZE: u32 = 0x1000;

const PAGE_BUFFER_END: u32 = 0x200;
const PAGE_ECC: u32 = 0x800;
const SPARE: u32 = 0x900;
const SPARE_END: u32 = 0x90C;

/// Put the registers and the buffers of the controller on the bus.
pub fn attach(image: NandImage, bus: &mut Bus) {
    let controller = Rc::new(RefCell::new(Controller::new(image)));
    let buffers = Box::new(Buffers(controller.clone()));
    bus.attach(REGISTERS, REGISTERS_SIZE, Box::new(controller));
    bus.attach(BUFFERS, BUFFERS_SIZE, buffers);
}

/// The buffers keep the last page that the controller read.
struct Buffers(Rc<RefCell<Controller>>);

impl Device for Buffers {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let at = match offset {
            0..PAGE_BUFFER_END => offset,
            PAGE_ECC => PAGE_BUFFER_END,
            SPARE..SPARE_END => PAGE_BUFFER_END + 4 + (offset - SPARE),
            _ => return Err(unknown_buffer(offset)),
        };
        Ok(word(&self.0.borrow().page, at as usize))
    }

    /// Only a write to the NAND needs this, and we do not emulate it.
    fn write(&mut self, offset: u32, _: u32, _: &mut Memory) -> Result<(), Fault> {
        Err(unknown_buffer(offset))
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn unknown_buffer(offset: u32) -> Fault {
    Fault::Register {
        device: "NAND buffer",
        offset,
    }
}
