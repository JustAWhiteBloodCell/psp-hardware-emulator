//! The Memory Stick controller. See docs/hardware/memory-stick.md.

mod interface;
mod packet;
mod stick;

pub use stick::Stick;

use crate::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::interface::Interface,
    saved_state::{Section, SectionId, StateError, StateFile, Value},
};

const DEVICE: &str = "Memory Stick controller";
const LINE: u64 = 1 << 7;

/// Bit 0 is 1 while a program runs.
const PROGRAM_CONTROL: u32 = 0x00;
const SETUP: u32 = 0x04;
const PACKET: u32 = 0x30;
/// This register and the DMA request have 32 bits.
const FIFO: u32 = 0x34;
const STATUS: u32 = 0x38;
const CONTROL: u32 = 0x3C;
const DMA_REQUEST: u32 = 0x40;

/// A bit of the status. The INT register of the stick is not 0.
const HAS_INT: u32 = 1 << 13;

const SETUP_RESET: u32 = 1 << 0;
const CONTROL_RESET: u32 = 1 << 15;
const CLEAR_INTERRUPT: u32 = 1 << 11;
const ENABLE_INTERRUPT: u32 = 1 << 13;
const SERIAL: u32 = 1 << 14;
/// We do not know the function of these bits.
const UNKNOWN_CONTROL: u32 = 1 << 4 | 0b111;

/// A register of 16 bits. A write of its reset bit makes it 0.
struct Register {
    reset: u32,
    /// The other bits that the driver sets.
    known: u32,
    value: u32,
}

pub struct MemoryStick {
    setup: Register,
    control: Register,
    interface: Interface,
    stick: Option<Stick>,
}

impl Default for MemoryStick {
    fn default() -> Self {
        Self {
            setup: Register::new(SETUP_RESET, 0x025C),
            control: Register::new(CONTROL_RESET, SERIAL | ENABLE_INTERRUPT | UNKNOWN_CONTROL),
            interface: Interface::default(),
            stick: None,
        }
    }
}

impl MemoryStick {
    pub fn insert(&mut self, stick: Stick) {
        self.stick = Some(stick);
    }

    fn read_register(&self, offset: u32) -> Result<u32, Fault> {
        match offset {
            // No program can start.
            PROGRAM_CONTROL => Ok(0),
            SETUP => Ok(self.setup.value),
            STATUS => Ok(self.interface.status() | self.stick_status()),
            CONTROL => Ok(self.control.value),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write_register(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        match offset {
            SETUP => self.setup.write(value),
            PACKET => self.start_packet(value),
            CONTROL => self.write_control(value),
            _ => Err(unknown_register(offset)),
        }
    }

    /// The bits of the status that come from the stick.
    fn stick_status(&self) -> u32 {
        let Some(stick) = &self.stick else {
            return 0;
        };
        let interrupt = stick.interrupt();
        let line = if interrupt == 0 { 0 } else { HAS_INT };
        if stick.is_parallel() && self.is_parallel() {
            line | parallel_bits(interrupt)
        } else {
            line
        }
    }

    fn is_parallel(&self) -> bool {
        self.control.value & SERIAL == 0
    }

    fn start_packet(&mut self, value: u32) -> Result<(), Fault> {
        let is_parallel = self.is_parallel();
        let stick = self.stick.as_ref();
        if stick.is_some_and(|stick| stick.is_parallel() != is_parallel) {
            let what = "a packet in a different mode than the stick";
            return Err(unsupported(what, value));
        }
        self.interface.start(value, stick)
    }

    fn write_control(&mut self, value: u32) -> Result<(), Fault> {
        self.control.write(value & !CLEAR_INTERRUPT)?;
        if value & CONTROL_RESET != 0 {
            self.interface = Interface::default();
        } else if value & CLEAR_INTERRUPT != 0 {
            self.interface.clear_interrupt();
        }
        Ok(())
    }
}

/// Bits 0 and 5 to 7 of the INT register are bits 0 to 3 of the status.
fn parallel_bits(interrupt: u8) -> u32 {
    u32::from(interrupt & 1 | interrupt >> 4 & 0b1110)
}

impl Register {
    const fn new(reset: u32, known: u32) -> Self {
        Self {
            reset,
            known,
            value: 0,
        }
    }

    fn write(&mut self, value: u32) -> Result<(), Fault> {
        let unknown = value & !(self.reset | self.known);
        if unknown != 0 {
            return Err(unsupported("the register bits", unknown));
        }
        self.value = if value & self.reset == 0 { value } else { 0 };
        Ok(())
    }
}

impl Device for MemoryStick {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let word = (offset == FIFO).then(|| self.interface.send()).flatten();
        word.ok_or(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match (offset, value) {
            (FIFO, _) => self.interface.receive(value, self.stick.as_mut()),
            (DMA_REQUEST, 0) => Ok(()),
            (DMA_REQUEST, _) => Err(unsupported("the request for a transfer", value)),
            _ => Err(unknown_register(offset)),
        }
    }

    fn read_narrow(&mut self, offset: u32, width: Narrow) -> Option<Result<u32, Fault>> {
        (width == Narrow::Bits16).then(|| self.read_register(offset))
    }

    fn write_narrow(
        &mut self,
        offset: u32,
        width: Narrow,
        value: u32,
        _: &mut Memory,
    ) -> Option<Result<(), Fault>> {
        (width == Narrow::Bits16).then(|| self.write_register(offset, value))
    }

    fn interrupts(&self) -> u64 {
        let is_enabled = self.control.value & ENABLE_INTERRUPT != 0;
        if is_enabled && self.interface.has_interrupt() {
            LINE
        } else {
            0
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 3,
        };
        let Self {
            setup,
            control,
            interface,
            stick,
        } = self;
        file.section(id, |section| {
            section.value(setup)?;
            section.value(control)?;
            section.value(interface)?;
            // The user inserts the same stick before the load.
            let mut has_stick = stick.is_some();
            section.value(&mut has_stick)?;
            section.check(
                has_stick == stick.is_some(),
                "it needs the same Memory Stick",
            )?;
            stick.as_mut().map_or(Ok(()), |stick| section.value(stick))
        })
    }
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

impl Value for Register {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            // The construction gives them.
            reset: _,
            known: _,
            value,
        } = self;
        section.value(value)
    }
}
