//! The NAND and its controller. See docs/hardware/nand.md.

mod changes;
mod controller;
mod image;
mod page_ecc;
mod work;

use crate::{
    address::PhysAddr,
    bus::Bus,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
};
pub use changes::ChangedPage;
use controller::Controller;
pub use image::{IMAGE_SIZE, NandImage, PAGE_SIZE, PAGES};
use std::{cell::RefCell, rc::Rc};

const REGISTERS: PhysAddr = PhysAddr(0x1D10_1000);
const REGISTERS_SIZE: u32 = 0x400;
const BUFFERS: PhysAddr = PhysAddr(0x1FF0_0000);
const BUFFERS_SIZE: u32 = 0x1000;

const PAGE_BUFFER_END: u32 = 0x200;
const PAGE_ECC: u32 = 0x800;
const SPARE: u32 = 0x900;
const SPARE_END: u32 = 0x90C;

/// The handle of the machine to the contents of the chip.
#[derive(Clone)]
pub struct Nand(Rc<RefCell<Controller>>);

impl Nand {
    pub(crate) fn new(image: NandImage) -> Self {
        Self(Rc::new(RefCell::new(Controller::new(image))))
    }

    /// The chip keeps its pages, but the controller keeps nothing.
    pub(crate) fn lose_power(&self) -> Result<(), Fault> {
        self.0.borrow_mut().lose_power()
    }

    /// Put the registers and the buffers of the controller on the bus.
    pub(crate) fn attach_to(&self, bus: &mut Bus) {
        let Self(controller) = self;
        let buffers = Box::new(Buffers(controller.clone()));
        bus.attach(REGISTERS, REGISTERS_SIZE, Box::new(controller.clone()));
        bus.attach(BUFFERS, BUFFERS_SIZE, buffers);
    }

    /// The pages that are different from the image at the start, in the sequence of their numbers.
    pub fn changes(&self) -> Vec<ChangedPage> {
        self.0.borrow().image.changes()
    }

    /// Counts each change of a page. A saved state does not have this number.
    pub fn write_count(&self) -> u64 {
        self.0.borrow().image.write_count()
    }

    /// Continues with the changes of an earlier run. Do this before the first step.
    pub fn apply(&self, changes: &[ChangedPage]) {
        self.0.borrow_mut().image.apply(changes);
    }
}

/// Makes the chip with its controller, and puts it on the bus.
pub fn attach(image: NandImage, bus: &mut Bus) -> Nand {
    let nand = Nand::new(image);
    nand.attach_to(bus);
    nand
}

/// A read fills the buffers, and a write uses them.
struct Buffers(Rc<RefCell<Controller>>);

impl Device for Buffers {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        Ok(word(&self.0.borrow().page, position_in_page(offset)?))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let at = position_in_page(offset)?;
        self.0.borrow_mut().page[at..][..4].copy_from_slice(&value.to_le_bytes());
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        // The registers of the controller have their own slot.
        let Self(_) = self;
        file.saved_by(controller::DEVICE);
        Ok(())
    }
}

fn position_in_page(offset: u32) -> Result<usize, Fault> {
    let at = match offset {
        0..PAGE_BUFFER_END => offset,
        PAGE_ECC => PAGE_BUFFER_END,
        SPARE..SPARE_END => PAGE_BUFFER_END + 4 + (offset - SPARE),
        _ => return Err(unknown_buffer(offset)),
    };
    Ok(at as usize)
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
