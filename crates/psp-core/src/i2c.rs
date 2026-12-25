//! The I2C port. See docs/hardware/i2c.md.

use crate::{
    audio_codec::AudioCodec,
    clock_generator::ClockGenerator,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::Warning,
};
use std::collections::VecDeque;

const DEVICE: &str = "I2C";
const STATUS: u32 = 0x00;
const COMMAND: u32 = 0x04;
const LENGTH: u32 = 0x08;
const DATA: u32 = 0x0C;
const SPEED_1: u32 = 0x10;
const SPEED_2: u32 = 0x14;
const ENABLE: u32 = 0x1C;
const INTERRUPT_STATE: u32 = 0x28;
const INTERRUPT_ENABLE: u32 = 0x2C;

const WRITE: u32 = 0x85;
const WRITE_AND_STOP: u32 = 0x87;
const READ: u32 = 0x8A;
const CLOCK_WRITE: u8 = 0xD2;
const CLOCK_READ: u8 = 0xD3;
const CODEC_WRITE: u8 = 0x34;
const TRANSFER_END: u32 = 1;
const INTERRUPT_LINE: u64 = 1 << 12;
const MAX_LENGTH: u32 = 15;
/// A command with a different number of bytes is a fault.
const QUEUE_SIZE: usize = MAX_LENGTH as usize + 1;

pub struct I2c {
    clock: ClockGenerator,
    codec: AudioCodec,
    /// The last address byte asked the clock generator for data.
    is_reading_clock: bool,
    transmit: Vec<u8>,
    receive: VecDeque<u8>,
    command: u32,
    /// The number of bytes, minus 1.
    length: u32,
    speed: [u32; 2],
    enable: u32,
    interrupt_state: u32,
    interrupt_enable: u32,
}

impl I2c {
    pub fn new(clock: ClockGenerator) -> Self {
        Self {
            clock,
            codec: AudioCodec::default(),
            is_reading_clock: false,
            transmit: Vec::new(),
            receive: VecDeque::new(),
            command: 0,
            length: 0,
            speed: [0; 2],
            enable: 0,
            interrupt_state: 0,
            interrupt_enable: 0,
        }
    }

    /// The level code of each side of the speakers, or nothing if the side is silent.
    /// See docs/hardware/i2c.md#audio-codec
    pub fn sound_levels(&self) -> [Option<u8>; 2] {
        self.codec.sound_levels()
    }

    fn start(&mut self, command: u32) -> Result<(), Fault> {
        match command {
            WRITE | WRITE_AND_STOP => self.send()?,
            READ if self.is_reading_clock => {
                self.receive = self.clock.read(self.byte_count())?.into();
            }
            READ => return Err(unsupported("a read with no chip address, command", command)),
            _ => return Err(unsupported("the command", command)),
        }
        self.command = command;
        self.interrupt_state |= TRANSFER_END;
        Ok(())
    }

    fn send(&mut self) -> Result<(), Fault> {
        let bytes = std::mem::take(&mut self.transmit);
        if bytes.len() != self.byte_count() {
            return Err(unsupported("the length", self.length));
        }
        self.is_reading_clock = bytes[0] == CLOCK_READ;
        match bytes[0] {
            CLOCK_WRITE => self.clock.write(&bytes[1..]),
            CODEC_WRITE => self.codec.write(&bytes[1..]),
            CLOCK_READ if bytes.len() == 1 => Ok(()),
            address => Err(unsupported("the chip address", address.into())),
        }
    }

    fn byte_count(&self) -> usize {
        self.length as usize + 1
    }
}

impl Device for I2c {
    /// Bit 15 shows a busy port in some registers. It is always 0.
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            // Each transfer is correct or a fault, so there is no error to show.
            STATUS | COMMAND => Ok(0),
            LENGTH => Ok(self.length),
            DATA => self.receive.pop_front().map(u32::from).ok_or(unsupported(
                "a read of an empty queue after command",
                self.command,
            )),
            SPEED_1 => Ok(self.speed[0]),
            SPEED_2 => Ok(self.speed[1]),
            ENABLE => Ok(self.enable),
            INTERRUPT_STATE => Ok(self.interrupt_state),
            INTERRUPT_ENABLE => Ok(self.interrupt_enable),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            COMMAND => self.start(value)?,
            LENGTH if value <= MAX_LENGTH => self.length = value,
            LENGTH => return Err(unsupported("the length", value)),
            DATA => self.transmit.push(value as u8),
            SPEED_1 => self.speed[0] = value,
            SPEED_2 => self.speed[1] = value,
            ENABLE if value <= 1 => self.enable = value,
            ENABLE => return Err(unsupported("the enable value", value)),
            INTERRUPT_STATE => self.interrupt_state &= !value,
            INTERRUPT_ENABLE if value <= TRANSFER_END => self.interrupt_enable = value,
            INTERRUPT_ENABLE => return Err(unsupported("the interrupt enable value", value)),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.codec.warnings().to_vec()
    }

    fn interrupts(&self) -> u64 {
        if self.interrupt_state & self.interrupt_enable != 0 {
            INTERRUPT_LINE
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
            clock,
            codec,
            is_reading_clock,
            transmit,
            receive,
            command,
            length,
            speed,
            enable,
            interrupt_state,
            interrupt_enable,
        } = self;
        file.section(id, |section| {
            section.value(clock)?;
            section.value(codec)?;
            section.value(is_reading_clock)?;
            section.list(transmit, QUEUE_SIZE)?;
            section.queue(receive, QUEUE_SIZE)?;
            section.value(command)?;
            section.value(length)?;
            section.check(*length <= MAX_LENGTH, "the length of a transfer")?;
            section.value(speed)?;
            section.value(enable)?;
            section.value(interrupt_state)?;
            section.value(interrupt_enable)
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
