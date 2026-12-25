//! The DMA channel that gives data to the Media Engine. See docs/hardware/dma.md#channel-2.

use crate::{
    address::PhysAddr,
    device::Device,
    dma_copy::Interrupts,
    dma_descriptor::{
        CONFIGURATION, COUNT_BITS, DESCRIPTOR_LIMIT, Descriptor, ENABLE, INTERRUPT_AT_END, LINE,
        START, physical,
    },
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};
use std::{cell::Cell, rc::Rc};

const DEVICE: &str = "DMA channel 2";
const NUMBER: u32 = 2;
/// The only form of the driver, without the number of bytes and the interrupt bit.
const CONTROL: u32 = 0x0A90_9000;

/// Data for an address of the Media Engine.
#[derive(Debug, PartialEq, Eq)]
pub struct Piece {
    pub at: PhysAddr,
    pub data: Vec<u8>,
}

/// The registers of the channel. It cannot see the local RAM, so the machine takes the data.
pub struct Channel {
    descriptor: Descriptor,
    configuration: u32,
    is_complete: Rc<Cell<bool>>,
    pieces: Vec<Piece>,
}

impl Channel {
    #[must_use]
    pub fn new(interrupts: &mut Interrupts) -> Self {
        Self {
            descriptor: Descriptor::default(),
            configuration: 0,
            is_complete: interrupts.connect(NUMBER, DEVICE),
            pieces: Vec::new(),
        }
    }

    /// The data of the last start, in its sequence.
    pub fn take_pieces(&mut self) -> Vec<Piece> {
        std::mem::take(&mut self.pieces)
    }

    fn register(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        self.descriptor.register(offset).ok_or(Fault::Register {
            device: DEVICE,
            offset,
        })
    }

    fn run(&mut self, memory: &Memory) -> Result<(), Fault> {
        for _ in 0..DESCRIPTOR_LIMIT {
            self.read_piece(memory)?;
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

    fn read_piece(&mut self, memory: &Memory) -> Result<(), Fault> {
        let Descriptor {
            source,
            destination,
            control,
            ..
        } = &mut self.descriptor;
        let count = *control & COUNT_BITS;
        if *control & !(INTERRUPT_AT_END | COUNT_BITS) != CONTROL || count == 0 {
            return Err(unsupported("the control value", *control));
        }
        let data = memory.slice(physical(*source), count as usize)?.to_vec();
        self.pieces.push(Piece {
            at: physical(*destination),
            data,
        });
        *source = source.wrapping_add(count);
        *destination = destination.wrapping_add(count);
        *control &= !COUNT_BITS;
        Ok(())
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
            // The machine takes them in the step of the start.
            pieces: _,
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

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
