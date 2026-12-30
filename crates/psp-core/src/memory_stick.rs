//! The Memory Stick controller. See docs/hardware/memory-stick.md.

mod attributes;
mod command;
mod fat_volume;
mod format;
mod interface;
pub mod interface_1;
mod link;
mod packet;
mod program;
mod stick;
mod storage;
mod transfer;

pub use stick::Stick;
pub use storage::{SECTOR_SIZE, Sector, Storage, StorageError};

use crate::{
    device::{Device, Narrow},
    fault::Fault,
    memory::Memory,
    memory_stick::{
        interface::Interface,
        link::{Link, Mode},
        program::ProgramUnit,
    },
    saved_state::{Section, SectionId, StateError, StateFile, Value},
};

const DEVICE: &str = "Memory Stick controller";
const LINE: u64 = 1 << 7;
/// See docs/hardware/memory-stick.md#dma
const DMA_DEVICE: u32 = 1;

const PROGRAM_CONTROL: u32 = 0x00;
const PROGRAM_ADDRESS: u32 = 0x02;
const SETUP: u32 = 0x04;
const PROGRAM_RESULT: u32 = 0x08;
const COUNTER_0: u32 = 0x10;
const COUNTER_1: u32 = 0x12;
const COUNTER_2: u32 = 0x14;
const PROGRAM_WORD: u32 = 0x20;
/// The only register of 8 bits.
const PORT_A: u32 = 0x24;
/// This register, the FIFO and the DMA request have 32 bits.
const PORT_B: u32 = 0x28;
const PACKET: u32 = 0x30;
const FIFO: u32 = 0x34;
const STATUS: u32 = 0x38;
const CONTROL: u32 = 0x3C;
const DMA_REQUEST: u32 = 0x40;

const SETUP_RESET: u32 = 1 << 0;
const ENABLE_PROGRAM_INTERRUPT: u32 = 1 << 2;
const CONTROL_RESET: u32 = 1 << 15;
const CLEAR_INTERRUPT: u32 = 1 << 11;
const ENABLE_INTERRUPT: u32 = 1 << 13;
const SERIAL: u32 = 1 << 14;
/// We do not know the function of these bits.
const UNKNOWN_CONTROL: u32 = 1 << 4 | 0b111;

/// A register of 16 bits. A write of its reset bit gives it its first value.
struct Register {
    reset: u32,
    first: u32,
    /// The other bits that the driver sets.
    known: u32,
    value: u32,
}

pub struct MemoryStick {
    setup: Register,
    control: Register,
    interface: Interface,
    program: ProgramUnit,
    stick: Option<Stick>,
    /// Syscon controls it.
    has_power: bool,
}

impl Default for MemoryStick {
    fn default() -> Self {
        Self {
            setup: Register::new(SETUP_RESET, 0, 0x025C),
            control: Register::new(
                CONTROL_RESET,
                SERIAL,
                SERIAL | ENABLE_INTERRUPT | UNKNOWN_CONTROL,
            ),
            interface: Interface::default(),
            program: ProgramUnit::default(),
            stick: None,
            has_power: false,
        }
    }
}

impl MemoryStick {
    pub fn insert(&mut self, stick: Stick) {
        self.stick = Some(stick);
    }

    pub fn remove(&mut self) {
        self.stick = None;
    }

    pub fn has_stick(&self) -> bool {
        self.stick.is_some()
    }

    /// The stick stays in the console, but it has no power also.
    pub(crate) fn lose_power(&mut self) {
        self.switch_off();
        self.reset();
    }

    /// The controller is a part of the main chip, but the stick and its power are not.
    pub(crate) fn reset(&mut self) {
        *self = Self {
            stick: self.stick.take(),
            has_power: self.has_power,
            ..Self::default()
        };
    }

    /// Starts the power of the stick.
    pub fn switch_on(&mut self) {
        self.has_power = true;
    }

    /// The stick keeps only its sectors.
    pub fn switch_off(&mut self) {
        self.has_power = false;
        if let Some(stick) = &mut self.stick {
            stick.reset();
        }
    }

    /// Bit N is 1 if device N of the DMA controller can move a word.
    pub fn dma_requests(&self) -> u32 {
        let has_word = self.interface.requests_dma() || self.program.requests_dma();
        u32::from(has_word) << DMA_DEVICE
    }

    fn read_register(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            PROGRAM_CONTROL => Ok(self.program.control()),
            PROGRAM_ADDRESS => Ok(self.program.address()),
            PROGRAM_RESULT => Ok(self.program.result()),
            COUNTER_0 => Ok(self.program.counter(0)),
            COUNTER_1 => Ok(self.program.counter(1)),
            COUNTER_2 => Ok(self.program.counter(2)),
            SETUP => Ok(self.setup.value),
            STATUS => Ok(self.status()),
            CONTROL => Ok(self.control.value),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write_register(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        match offset {
            PROGRAM_CONTROL => {
                let (program, interface, link) = self.connect();
                program.write_control(value, interface, link)
            }
            PROGRAM_ADDRESS => self.program.set_address(value),
            COUNTER_0 => self.program.set_counter(0, value),
            COUNTER_1 => self.program.set_counter(1, value),
            COUNTER_2 => self.program.set_counter(2, value),
            PROGRAM_WORD => self.program.write_word(value),
            SETUP => self.write_setup(value),
            PACKET => self.start_packet(value),
            CONTROL => self.write_control(value),
            _ => Err(unknown_register(offset)),
        }
    }

    fn status(&mut self) -> u32 {
        let (_, interface, link) = self.connect();
        interface.status() | link.status()
    }

    /// The two parts that send packets, and their connection to the stick.
    fn connect(&mut self) -> (&mut ProgramUnit, &mut Interface, Link<'_>) {
        let mode = if self.control.value & SERIAL == 0 {
            Mode::Parallel
        } else {
            Mode::Serial
        };
        let link = Link {
            mode,
            stick: self.stick.as_mut().filter(|_| self.has_power),
        };
        (&mut self.program, &mut self.interface, link)
    }

    fn start_packet(&mut self, value: u32) -> Result<(), Fault> {
        if self.program.is_running() {
            return Err(unsupported("a packet during a program", value));
        }
        let (_, interface, link) = self.connect();
        interface.start(value, link)
    }

    fn write_setup(&mut self, value: u32) -> Result<(), Fault> {
        self.setup.write(value)?;
        if value & SETUP_RESET != 0 {
            self.program = ProgramUnit::default();
        }
        Ok(())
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

impl Register {
    const fn new(reset: u32, first: u32, known: u32) -> Self {
        Self {
            reset,
            first,
            known,
            value: first,
        }
    }

    fn write(&mut self, value: u32) -> Result<(), Fault> {
        let unknown = value & !(self.reset | self.known);
        if unknown != 0 {
            return Err(unsupported("the register bits", unknown));
        }
        self.value = if value & self.reset == 0 {
            value
        } else {
            self.first
        };
        Ok(())
    }
}

impl Device for MemoryStick {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        let (program, interface, link) = self.connect();
        let word = match offset {
            PORT_B => program.read_port_b(interface, link)?,
            FIFO => interface.send(),
            _ => None,
        };
        word.ok_or(unknown_register(offset))
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (program, interface, link) = self.connect();
        match offset {
            PORT_B => program.write_port_b(value, interface, link),
            FIFO => interface.receive(value, link),
            DMA_REQUEST => interface.set_dma_packet(value),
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
        match (width, offset) {
            (Narrow::Bits8, PORT_A) => {
                let (program, interface, link) = self.connect();
                Some(program.write_port_a(value as u8, interface, link))
            }
            (Narrow::Bits8, _) => None,
            (Narrow::Bits16, _) => Some(self.write_register(offset, value)),
        }
    }

    fn interrupts(&self) -> u64 {
        let interface = self.control.value & ENABLE_INTERRUPT != 0;
        let program = self.setup.value & ENABLE_PROGRAM_INTERRUPT != 0;
        if interface && self.interface.has_interrupt() || program && self.program.has_interrupt() {
            LINE
        } else {
            0
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 9,
        };
        let Self {
            setup,
            control,
            interface,
            program,
            stick,
            has_power,
        } = self;
        file.section(id, |section| {
            section.value(setup)?;
            section.value(control)?;
            section.value(interface)?;
            section.value(program)?;
            section.value(has_power)?;
            // The user inserts the same stick before the load.
            let mut has_stick = stick.is_some();
            section.value(&mut has_stick)?;
            section.check(
                has_stick == stick.is_some(),
                "the stick is not in the same place",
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
            first: _,
            known: _,
            value,
        } = self;
        section.value(value)
    }
}
