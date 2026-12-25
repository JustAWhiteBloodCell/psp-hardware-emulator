//! The unit that decodes video. See docs/hardware/video-decoder.md

mod address;
mod bit_reader;
mod input;
mod slice;

use crate::{
    access::Access,
    fault::Fault,
    saved_state::{Section, StateError},
    video_decoder::SharedDecoder,
    warning::{Warning, Warnings},
};
use bit_reader::BitReader;
use input::Input;

const DEVICE: &str = "video unit";
/// Bit 0 is 1 if a part of the unit is ready. Each part does its work immediately.
const READY: u32 = 1;

mod register {
    pub const RESET: u32 = 0;
    pub const WINDOW: u32 = 0x111;
    pub const MEMORY_MODE: u32 = 0x112;
    /// A read gives the ready bit.
    pub const INPUT_ADDRESS: u32 = 0x200;
    pub const INPUT_BLOCKS: u32 = 0x201;
    pub const INPUT_MODE: u32 = 0x202;
    pub const INPUT_START: u32 = 0x203;
    pub const READER_MODE: u32 = 0x350;
    pub const READER_COUNT: u32 = 0x360;
    pub const READER_READY: u32 = 0x361;
    pub const READER_RESULT: u32 = 0x362;
    pub const READER_END: u32 = 0x363;
    pub const FIRST_BYTE_READY: u32 = 0x370;
    pub const FIRST_BYTE: u32 = 0x371;
}

pub struct VideoUnit {
    /// The user selected this. No console does it.
    is_never_ready: bool,
    input: Input,
    reader: BitReader,
    warnings: Warnings,
    /// It is outside the console, so it is not in the state.
    decoder: Option<SharedDecoder>,
}

impl Default for VideoUnit {
    fn default() -> Self {
        Self {
            is_never_ready: false,
            input: Input::default(),
            reader: BitReader::default(),
            warnings: Warnings::new(DEVICE),
            decoder: None,
        }
    }
}

impl VideoUnit {
    /// The firmware then gives its own error for each picture.
    pub fn keep_busy(&mut self) {
        self.is_never_ready = true;
    }

    pub fn connect(&mut self, decoder: SharedDecoder) {
        self.decoder = Some(decoder);
    }

    pub fn warnings(&self) -> &[Warning] {
        self.warnings.list()
    }

    pub fn read(&mut self, number: u32) -> Result<u32, Fault> {
        if self.is_never_ready {
            return self.read_never_ready(number);
        }
        match number {
            register::INPUT_ADDRESS
            | register::READER_MODE
            | register::READER_COUNT
            | register::READER_READY => Ok(READY),
            register::READER_RESULT => Ok(self.reader.result()),
            register::READER_END => Ok(self.reader.is_after_end().into()),
            register::FIRST_BYTE_READY => Ok(self.reader.first().is_some().into()),
            register::FIRST_BYTE => Ok(self.reader.first().unwrap_or(0).into()),
            _ => Err(unknown_register(number)),
        }
    }

    pub fn write(&mut self, number: u32, value: u32, bus: &mut impl Access) -> Result<(), Fault> {
        if self.is_never_ready && number != register::RESET {
            return self.write_never_ready(number);
        }
        match number {
            register::RESET => self.reset(value),
            register::WINDOW => self.input.set_window(value),
            register::MEMORY_MODE => self.input.set_memory_mode(value),
            register::INPUT_ADDRESS => self.input.set_address(value),
            register::INPUT_BLOCKS => self.input.set_blocks(value),
            register::INPUT_MODE => only(1, "the mode of the data", value),
            register::INPUT_START => {
                only(0, "the start of the data", value)?;
                self.reader.finish_part(&mut self.input, bus)?;
                self.input.start();
                self.reader = BitReader::default();
                Ok(())
            }
            register::READER_MODE => self.set_reader_mode(value, bus),
            register::READER_COUNT => self.read_bits(value, bus),
            _ => Err(unknown_register(number)),
        }
    }

    fn set_reader_mode(&mut self, mode: u32, bus: &mut impl Access) -> Result<(), Fault> {
        if mode == bit_reader::DECODE_SLICE {
            return self.start_slice(bus);
        }
        self.reader.set_mode(mode, &mut self.input, bus)?;
        if mode == bit_reader::FIND_PART && self.reader.first().is_none() {
            self.warnings
                .add("found no more data for the register", register::READER_MODE);
        }
        Ok(())
    }

    fn start_slice(&mut self, bus: &mut impl Access) -> Result<(), Fault> {
        if self.decoder.is_none() {
            let first = self.reader.first().unwrap_or(0);
            return Err(unsupported(
                "a picture without a decoder, with the first byte",
                first.into(),
            ));
        }
        slice::finish(&mut self.reader, &mut self.input, bus)
    }

    fn read_bits(&mut self, count: u32, bus: &mut impl Access) -> Result<(), Fault> {
        self.reader.read(count, &mut self.input, bus)?;
        if self.reader.is_after_end() {
            self.warnings.add(
                "gave zeros after the end of the data for the register",
                register::READER_COUNT,
            );
        }
        Ok(())
    }

    fn read_never_ready(&mut self, number: u32) -> Result<u32, Fault> {
        if number != register::INPUT_ADDRESS {
            return Err(unknown_register(number));
        }
        self.warnings
            .add("is never ready, so it gave 0 for register", number);
        Ok(0)
    }

    fn write_never_ready(&mut self, number: u32) -> Result<(), Fault> {
        match number {
            register::WINDOW
            | register::MEMORY_MODE
            | register::INPUT_ADDRESS..=register::INPUT_START => {
                self.warnings
                    .add("is never ready, so it ignored register", number);
                Ok(())
            }
            _ => Err(unknown_register(number)),
        }
    }

    /// The firmware writes 1, waits and writes 0. We think that this removes all data.
    fn reset(&mut self, value: u32) -> Result<(), Fault> {
        if value > 1 {
            return Err(unsupported("the reset value", value));
        }
        self.input = Input::default();
        self.reader = BitReader::default();
        Ok(())
    }

    /// The state of a program version without a decoder. It had only the warnings.
    pub(crate) fn idle_state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        self.input = Input::default();
        self.reader = BitReader::default();
        section.value(&mut self.warnings)
    }

    /// The option belongs to the run, and not to the state.
    pub(crate) fn state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            is_never_ready: _,
            input,
            reader,
            warnings,
            decoder: _,
        } = self;
        section.value(input)?;
        section.value(reader)?;
        section.value(warnings)
    }
}

/// The program uses only one value of some registers.
fn only(known: u32, what: &'static str, value: u32) -> Result<(), Fault> {
    if value == known {
        Ok(())
    } else {
        Err(unsupported(what, value))
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
