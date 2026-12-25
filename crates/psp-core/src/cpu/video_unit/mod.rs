//! The unit that decodes video. See docs/hardware/video-decoder.md

mod address;
mod bit_reader;
mod input;
mod macroblocks;
mod output;
mod register;
mod slice;

use crate::{
    access::Access,
    fault::Fault,
    saved_state::{Section, StateError},
    video_decoder::{DecodeError, Picture, SharedDecoder},
    warning::{Warning, Warnings},
};
use bit_reader::BitReader;
use input::Input;
use macroblocks::Macroblocks;
use output::Output;

const DEVICE: &str = "video unit";
/// Bit 0 is 1 if a part of the unit is ready. Each part does its work immediately.
const READY: u32 = 1;

pub struct VideoUnit {
    /// The user selected this. No console does it.
    is_never_ready: bool,
    input: Input,
    reader: BitReader,
    macroblocks: Macroblocks,
    output: Output,
    warnings: Warnings,
    /// It is outside the console, so it is not in the state.
    decoder: Option<SharedDecoder>,
    /// Only to use its memory again.
    picture: Picture,
}

impl Default for VideoUnit {
    fn default() -> Self {
        Self {
            is_never_ready: false,
            input: Input::default(),
            reader: BitReader::default(),
            macroblocks: Macroblocks::default(),
            output: Output::default(),
            warnings: Warnings::new(DEVICE),
            decoder: None,
            picture: Picture::default(),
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
            register::POSITION => Ok(self.macroblocks.position()),
            register::IS_LAST => Ok(self.macroblocks.is_complete().into()),
            register::HAS_ERROR => Ok(self.macroblocks.has_error().into()),
            _ if register::is_ready_bit(number) => Ok(READY),
            // `start_slice` gives the warning, because the program reads them for each macroblock.
            _ if register::is_macroblock_value(number) => Ok(0),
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
            register::SIZE => self.macroblocks.set_size(value),
            register::LAYOUT => Macroblocks::set_layout(value),
            register::NEXT_MACROBLOCK => self.start_macroblock(bus),
            register::OUTPUT..=register::LAST_OUTPUT => {
                self.output.set_address(number - register::OUTPUT, value)
            }
            _ if register::is_for_hardware(number) => Ok(()),
            _ => Err(unknown_register(number)),
        }
    }

    fn set_reader_mode(&mut self, mode: u32, bus: &mut impl Access) -> Result<(), Fault> {
        if mode == bit_reader::DECODE_SLICE {
            return self.start_slice(bus);
        }
        self.check_last_picture()?;
        self.reader.set_mode(mode, &mut self.input, bus)?;
        if mode == bit_reader::FIND_PART && self.reader.first().is_none() {
            self.warnings
                .add("found no more data for the register", register::READER_MODE);
        }
        Ok(())
    }

    /// The decoder needs each picture, because later ones can refer to it.
    fn check_last_picture(&self) -> Result<(), Fault> {
        if !self.macroblocks.is_started() || self.macroblocks.is_complete() {
            Ok(())
        } else {
            let place = self.macroblocks.position();
            Err(unsupported("a picture that ends at the macroblock", place))
        }
    }

    fn start_slice(&mut self, bus: &mut impl Access) -> Result<(), Fault> {
        if self.decoder.is_none() {
            let first = self.reader.first().unwrap_or(0);
            return Err(unsupported(
                "a picture without a decoder, with the first byte",
                first.into(),
            ));
        }
        self.warnings.add(
            "gave 0 for the values of the macroblocks, for a picture with the size",
            self.macroblocks.size(),
        );
        slice::finish(&mut self.reader, &mut self.input, bus)
    }

    /// The complete picture is ready at the last macroblock.
    fn start_macroblock(&mut self, bus: &mut impl Access) -> Result<(), Fault> {
        self.macroblocks.start_next()?;
        if self.macroblocks.is_complete() {
            self.decode(bus)?;
        }
        Ok(())
    }

    fn decode(&mut self, bus: &mut impl Access) -> Result<(), Fault> {
        let size = self.macroblocks.size();
        let Some(decoder) = &self.decoder else {
            return Err(unsupported("a picture without a decoder", size));
        };
        let zeros = self.reader.zeros();
        let stream = self.input.picture(zeros);
        let result = decoder.borrow_mut().decode(stream, &mut self.picture);
        self.input.remove_picture(zeros);
        match result {
            Ok(()) => self.write_picture(bus),
            Err(DecodeError::Data) => {
                self.macroblocks.set_error();
                self.warnings
                    .add("found an error in a picture with the size", size);
                Ok(())
            }
            Err(DecodeError::Unsupported(what)) => Err(unsupported(what, size)),
        }
    }

    fn write_picture(&self, bus: &mut impl Access) -> Result<(), Fault> {
        let size = self.macroblocks.size();
        let (width, height) = self.macroblocks.pixels();
        if !self.picture.has_size(width, height) {
            return Err(unsupported("a decoder with a different size than", size));
        }
        self.output.write(&self.picture, self.input.window(), bus)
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
        self.remove_data();
        Ok(())
    }

    fn remove_data(&mut self) {
        self.input = Input::default();
        self.reader = BitReader::default();
        self.macroblocks = Macroblocks::default();
        self.output = Output::default();
    }

    /// The state of a program version without a decoder. It had only the warnings.
    pub(crate) fn idle_state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        self.remove_data();
        section.value(&mut self.warnings)
    }

    /// The option belongs to the run, and not to the state.
    pub(crate) fn state(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            is_never_ready: _,
            input,
            reader,
            macroblocks,
            output,
            warnings,
            decoder: _,
            picture: _,
        } = self;
        section.value(input)?;
        section.value(reader)?;
        section.value(macroblocks)?;
        section.value(output)?;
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
