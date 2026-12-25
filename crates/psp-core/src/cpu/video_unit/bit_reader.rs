//! Finds the parts of a stream, and reads their bits.
//! See docs/hardware/video-decoder.md#bit-reader

use super::{input::Input, unsupported};
use crate::{
    access::Access,
    fault::Fault,
    saved_state::{Section, StateError, Value},
};

pub const FIND_PART: u32 = 0;
pub const READ_HEADER: u32 = 1;
pub const DECODE_SLICE: u32 = 2;
const MAXIMUM_BITS: u32 = 32;
const ADDITIONAL: u8 = 3;

#[derive(Default)]
pub struct BitReader {
    is_in_header: bool,
    /// There can be more bytes of the last part.
    is_open: bool,
    /// The first byte of the part, if the last search found one.
    first: Option<u8>,
    /// The number of bytes with the value 0 immediately before the next byte. 2 is the maximum.
    zeros: u8,
    /// The byte that the reader uses now, and how many of its low bits are not used.
    byte: u8,
    left: u8,
    result: u32,
    is_after_end: bool,
}

impl BitReader {
    pub fn first(&self) -> Option<u8> {
        self.first
    }

    pub fn result(&self) -> u32 {
        self.result
    }

    /// A program read more bits than the part has.
    pub fn is_after_end(&self) -> bool {
        self.is_after_end
    }

    pub fn set_mode(
        &mut self,
        mode: u32,
        input: &mut Input,
        bus: &mut impl Access,
    ) -> Result<(), Fault> {
        match mode {
            FIND_PART => self.find_part(input, bus),
            READ_HEADER => {
                self.is_in_header = true;
                Ok(())
            }
            _ => Err(unsupported("the mode of the bit reader", mode)),
        }
    }

    /// A part starts after the bytes 0, 0 and 1.
    fn find_part(&mut self, input: &mut Input, bus: &mut impl Access) -> Result<(), Fault> {
        *self = Self {
            zeros: self.zeros,
            ..Self::default()
        };
        while let Some(byte) = input.look(bus)? {
            input.advance(byte)?;
            let is_start = self.zeros == 2 && byte == 1;
            self.count_zeros(byte);
            if is_start {
                input.mark_part();
                self.first = input.look(bus)?;
                if let Some(first) = self.first {
                    self.is_open = true;
                    input.advance(first)?;
                }
                return Ok(());
            }
        }
        Ok(())
    }

    pub fn read(
        &mut self,
        count: u32,
        input: &mut Input,
        bus: &mut impl Access,
    ) -> Result<(), Fault> {
        if !self.is_in_header || count > MAXIMUM_BITS {
            return Err(unsupported("the number of bits", count));
        }
        self.result = 0;
        for _ in 0..count {
            self.result = self.result << 1 | self.bit(input, bus)?;
        }
        Ok(())
    }

    /// Uses all bytes to the end of the part. The decoder needs them.
    pub fn finish_part(&mut self, input: &mut Input, bus: &mut impl Access) -> Result<(), Fault> {
        // Later, the memory can already have the next picture.
        while self.is_open && self.next_byte(input, bus)?.is_some() {}
        self.is_open = false;
        self.left = 0;
        Ok(())
    }

    /// The zeros that can belong to the next start code.
    pub fn zeros(&self) -> u8 {
        self.zeros
    }

    fn bit(&mut self, input: &mut Input, bus: &mut impl Access) -> Result<u32, Fault> {
        if self.left == 0 {
            let Some(byte) = self.next_byte(input, bus)? else {
                self.is_after_end = true;
                return Ok(0);
            };
            self.byte = byte;
            self.left = 8;
        }
        self.left -= 1;
        Ok(u32::from(self.byte >> self.left & 1))
    }

    /// The next byte of the part, or nothing at its end. It does not use the next start code.
    fn next_byte(&mut self, input: &mut Input, bus: &mut impl Access) -> Result<Option<u8>, Fault> {
        let mut byte = input.look(bus)?;
        if self.zeros == 2 && byte == Some(ADDITIONAL) {
            input.advance(ADDITIONAL)?;
            self.zeros = 0;
            byte = input.look(bus)?;
        }
        let Some(byte) = byte.filter(|&byte| self.zeros < 2 || byte > ADDITIONAL) else {
            return Ok(None);
        };
        input.advance(byte)?;
        self.count_zeros(byte);
        Ok(Some(byte))
    }

    fn count_zeros(&mut self, byte: u8) {
        self.zeros = if byte == 0 {
            (self.zeros + 1).min(2)
        } else {
            0
        };
    }
}

impl Value for BitReader {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            is_in_header,
            is_open,
            first,
            zeros,
            byte,
            left,
            result,
            is_after_end,
        } = self;
        section.value(is_in_header)?;
        section.value(is_open)?;
        section.value(first)?;
        section.value(zeros)?;
        section.value(byte)?;
        section.value(left)?;
        section.value(result)?;
        section.value(is_after_end)?;
        section.check(*zeros <= 2 && *left <= 8, "the position of the bit reader")
    }
}
