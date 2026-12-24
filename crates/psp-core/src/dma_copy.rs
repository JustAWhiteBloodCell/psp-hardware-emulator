//! The DMA channel that copies memory. See docs/hardware/dma.md.

use crate::{
    address::PhysAddr,
    device::Device,
    dma_descriptor::{BURST_BITS, COUNT_BITS, Descriptor, INTERRUPT_AT_END},
    fault::Fault,
    memory::{Memory, check_alignment},
    saved_state::{SectionId, StateError, StateFile},
};
use std::{cell::Cell, rc::Rc};

const DEVICE: &str = "DMA copy";
const LINE: u64 = 1 << 21;
/// This channel in each interrupt register.
const CHANNEL_BIT: u32 = 1 << 4;

const CONFIGURATION: u32 = 0x10;
const ENABLE: u32 = 1;
/// The start bit, and the bits that let the channel send its two interrupts.
const START: u32 = 0xC001;

/// Marks an address that a user program gave. See docs/hardware/dma.md#addresses
const USER: u32 = 1 << 30;

const BOTH_ADDRESSES_INCREASE: u32 = 0b11 << 26;
const LARGEST_UNIT: usize = 16;

/// A list with more descriptors probably has no end.
const DESCRIPTOR_LIMIT: usize = 0x1_0000;

/// The registers of the channel.
pub struct Channel {
    descriptor: Descriptor,
    configuration: u32,
    is_complete: Rc<Cell<bool>>,
}

/// The interrupt registers of the channel.
pub struct Interrupts {
    is_complete: Rc<Cell<bool>>,
}

/// The two parts have different addresses.
#[must_use]
pub fn new() -> (Channel, Interrupts) {
    let is_complete = Rc::new(Cell::new(false));
    let channel = Channel {
        descriptor: Descriptor::default(),
        configuration: 0,
        is_complete: is_complete.clone(),
    };
    (channel, Interrupts { is_complete })
}

impl Channel {
    fn register(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        self.descriptor
            .register(offset)
            .ok_or(unknown_register(offset))
    }

    fn copy(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        let size = self.unit_size()?;
        check_alignment(PhysAddr(self.descriptor.source), size)?;
        check_alignment(PhysAddr(self.descriptor.destination), size)?;
        while self.descriptor.control & COUNT_BITS != 0 {
            let mut unit = [0; LARGEST_UNIT];
            let unit = &mut unit[..size];
            unit.copy_from_slice(memory.slice(physical(self.descriptor.source), size)?);
            memory
                .slice_mut(physical(self.descriptor.destination), size)?
                .copy_from_slice(unit);
            self.descriptor.source = self.descriptor.source.wrapping_add(size as u32);
            self.descriptor.destination = self.descriptor.destination.wrapping_add(size as u32);
            self.descriptor.control -= 1;
        }
        Ok(())
    }

    /// The number of bytes in a unit, if we know all bits of the control value.
    fn unit_size(&self) -> Result<usize, Fault> {
        let unit = self.descriptor.control >> 18 & 0b111;
        let size = 1 << unit;
        let known = BOTH_ADDRESSES_INCREASE | unit << 21 | unit << 18;
        let checked = !(INTERRUPT_AT_END | BURST_BITS | COUNT_BITS);
        if self.descriptor.control & checked == known && size <= LARGEST_UNIT {
            Ok(size)
        } else {
            Err(unsupported("the control value", self.descriptor.control))
        }
    }

    fn run(&mut self, memory: &mut Memory) -> Result<(), Fault> {
        for _ in 0..DESCRIPTOR_LIMIT {
            self.copy(memory)?;
            if self.descriptor.control & INTERRUPT_AT_END != 0 {
                self.is_complete.set(true);
            }
            if self.descriptor.next == 0 {
                self.configuration &= !ENABLE;
                return Ok(());
            }
            self.descriptor = Descriptor::load(self.descriptor.next, memory)?;
        }
        Err(unsupported("a list with no end at", self.descriptor.next))
    }
}

impl Device for Channel {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONFIGURATION => Ok(self.configuration),
            _ => self.register(offset).copied(),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        if offset != CONFIGURATION {
            *self.register(offset)? = value;
            return Ok(());
        }
        if value != 0 && value != START {
            return Err(unsupported("the configuration", value));
        }
        self.configuration = value;
        if value == START {
            self.run(memory)?;
        }
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.is_complete.get() { LINE } else { 0 }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            descriptor,
            configuration,
            is_complete,
        } = self;
        file.section(id, |section| {
            section.value(descriptor)?;
            section.value(configuration)?;
            let mut value = is_complete.get();
            section.value(&mut value)?;
            is_complete.set(value);
            Ok(())
        })
    }
}

impl Device for Interrupts {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            // The end, with and without the mask of the channel.
            0x04 | 0x14 if self.is_complete.get() => Ok(CHANNEL_BIT),
            // No copy ends with an error, because an error is a fault.
            0x04 | 0x14 | 0x0C | 0x18 => Ok(0),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        if offset != 0x08 && offset != 0x10 {
            return Err(unknown_register(offset));
        }
        if value & !CHANNEL_BIT != 0 {
            return Err(unsupported("the interrupt bits", value));
        }
        if offset == 0x08 && value != 0 {
            self.is_complete.set(false);
        }
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        // The channel has the same value.
        let Self { is_complete: _ } = self;
        file.saved_by(DEVICE);
        Ok(())
    }
}

fn physical(address: u32) -> PhysAddr {
    PhysAddr(address & !USER)
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
