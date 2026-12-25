//! The work of the unit for variable lengths.
//! See docs/hardware/media-engine.md#unit-for-variable-lengths

use super::{codes::unsupported, memory::BUFFER};
use crate::media_engine::MediaEngine;
use crate::{address::PhysAddr, fault::Fault, memory::Memory};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Signs {
    /// The highest bit of each value in the symbol is its sign.
    InSymbol,
    /// One bit follows the symbol for each value that is not 0.
    AfterSymbol,
}

#[derive(Clone, Copy)]
pub(super) struct Tables {
    /// The bits of the longest code. They select the byte with the symbol.
    pub(super) longest: u32,
    pub(super) symbols: PhysAddr,
    /// The length of the code for each symbol.
    pub(super) lengths: PhysAddr,
}

#[derive(Clone, Copy)]
pub(super) struct Codes {
    pub(super) signs: Signs,
    pub(super) count: u32,
    /// The symbols in a group. A group with one symbol has no bit at its start.
    pub(super) group: u32,
    pub(super) in_symbol: u32,
    pub(super) bits: u32,
    pub(super) tables: Tables,
    pub(super) data: PhysAddr,
    /// The position of the first bit in the data.
    pub(super) position: u32,
    /// The index of the first value in the row of four buffers.
    pub(super) result: u32,
}

impl MediaEngine {
    /// Reads the codes for which the last instruction started the unit.
    pub(in crate::media_engine) fn run_vme_codes(
        &mut self,
        shared: &mut Memory,
    ) -> Result<(), Fault> {
        let codes = self.vme.codes.borrow_mut().take_codes()?;
        let Some(codes) = codes else {
            return Ok(());
        };
        let position = Decoder {
            engine: self,
            shared,
            codes,
            position: codes.position,
        }
        .run()?;
        self.vme.codes.borrow_mut().complete(position);
        Ok(())
    }
}

struct Decoder<'a> {
    engine: &'a mut MediaEngine,
    shared: &'a mut Memory,
    codes: Codes,
    position: u32,
}

impl Decoder<'_> {
    /// Gives the position after the last code, or nothing if a symbol has no length.
    fn run(mut self) -> Result<Option<u32>, Fault> {
        let Codes {
            count,
            group,
            in_symbol,
            result,
            ..
        } = self.codes;
        for first in (result..result + count).step_by((group * in_symbol) as usize) {
            let has_codes = group == 1 || self.take_bits(1)? == 1;
            for symbol in 0..group {
                let values = if has_codes {
                    self.take_symbol()?
                } else {
                    Some(0)
                };
                let Some(values) = values else {
                    return Ok(None);
                };
                self.write_values(first + symbol * in_symbol, values)?;
            }
        }
        Ok(Some(self.position))
    }

    fn take_symbol(&mut self) -> Result<Option<u32>, Fault> {
        let tables = self.codes.tables;
        let code = self.bits(tables.longest)?;
        let symbol = self.byte(tables.symbols, code)?;
        let length = self.byte(tables.lengths, symbol)?;
        if length == 0 || length > tables.longest {
            return Ok(None);
        }
        self.position = self.position.wrapping_add(length);
        Ok(Some(symbol))
    }

    /// The first value is in the low bits of the symbol.
    fn write_values(&mut self, first: u32, symbol: u32) -> Result<(), Fault> {
        let Codes {
            in_symbol, bits, ..
        } = self.codes;
        for index in 0..in_symbol {
            let field = symbol >> (index * bits) & ((1 << bits) - 1);
            let value = self.signed(field)?;
            self.write_value(first + index, value)?;
        }
        Ok(())
    }

    fn signed(&mut self, field: u32) -> Result<i32, Fault> {
        let value = field.cast_signed();
        match self.codes.signs {
            Signs::InSymbol => {
                let unused = 32 - self.codes.bits;
                Ok(value << unused >> unused)
            }
            Signs::AfterSymbol if field == 0 => Ok(0),
            Signs::AfterSymbol => {
                let is_negative = self.take_bits(1)? == 1;
                Ok(if is_negative { -value } else { value })
            }
        }
    }

    /// Four values make a row, with one value in each buffer.
    fn write_value(&mut self, index: u32, value: i32) -> Result<(), Fault> {
        let row = index / 4;
        let mut memory = self.engine.vme.memory.borrow_mut();
        let address = index % 4 * BUFFER + row;
        (row < BUFFER)
            .then(|| memory.set_word(address, value.cast_unsigned()))
            .flatten()
            .ok_or(unsupported("a result after the last buffer", index))
    }

    fn take_bits(&mut self, count: u32) -> Result<u32, Fault> {
        let bits = self.bits(count)?;
        self.position = self.position.wrapping_add(count);
        Ok(bits)
    }

    /// The next bits. The first one is the highest bit of a byte.
    fn bits(&mut self, count: u32) -> Result<u32, Fault> {
        let first = self.position / 8;
        let mut window = 0;
        for index in first..first + 3 {
            window = window << 8 | self.byte(self.codes.data, index)?;
        }
        let unused = 24 - self.position % 8 - count;
        Ok(window >> unused & ((1 << count) - 1))
    }

    fn byte(&mut self, base: PhysAddr, index: u32) -> Result<u32, Fault> {
        let at = PhysAddr(base.0 + index);
        let bytes = self.engine.memory(at, self.shared)?.read(at)?;
        Ok(u8::from_le_bytes(bytes).into())
    }
}
