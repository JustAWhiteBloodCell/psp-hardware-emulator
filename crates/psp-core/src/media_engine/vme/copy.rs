//! The copies between the RAM and the VME. See docs/hardware/media-engine.md#copies-with-lines

use super::dma::{require, unsupported};
use crate::{address::PhysAddr, fault::Fault, media_engine::MediaEngine, memory::Memory};

/// The direction as the VME sees it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    WordsIn,
    WordsOut,
    /// The RAM gets the low 16 bits of each word.
    HalvesOut,
    /// The RAM gets the low 8 bits of each word.
    BytesOut,
}

/// The order of the words in the VME. It continues from one line of the RAM to the next one.
#[derive(Clone, Copy)]
pub(super) struct Rows {
    pub(super) start: u32,
    /// The number of words in a row, and the step between them.
    pub(super) words: u32,
    pub(super) step: u32,
    pub(super) row_step: u32,
}

#[derive(Clone, Copy)]
pub(super) struct Copy {
    pub(super) direction: Direction,
    pub(super) local: PhysAddr,
    pub(super) units: u32,
    pub(super) lines: u32,
    /// The bytes from the start of a line to the start of the next one.
    pub(super) line_step: u32,
    pub(super) rows: Rows,
}

impl Rows {
    pub(super) fn one_block(start: u32) -> Self {
        Self {
            start,
            words: 1,
            step: 0,
            row_step: 1,
        }
    }

    fn address(&self, word: u32) -> u32 {
        let in_row = word % self.words * self.step;
        let row = u64::from(word / self.words) * u64::from(self.row_step);
        // An address that is too large stays too large.
        let address = row + u64::from(self.start + in_row);
        address.try_into().unwrap_or(u32::MAX)
    }
}

impl Copy {
    fn unit_size(&self) -> u32 {
        match self.direction {
            Direction::WordsIn | Direction::WordsOut => 4,
            Direction::HalvesOut => 2,
            Direction::BytesOut => 1,
        }
    }

    /// We do not know a copy whose lines overlap.
    pub(super) fn check(&self) -> Result<(), Fault> {
        let size = self.unit_size();
        let has_space = self.line_step >= size * self.units && self.line_step.is_multiple_of(size);
        let is_known = self.lines == 1 || has_space;
        let what = "the lines of the copy with a step of";
        require(is_known, what, self.line_step)
    }
}

impl MediaEngine {
    pub(super) fn copy_vme(&mut self, copy: &Copy, shared: &mut Memory) -> Result<(), Fault> {
        for line in 0..copy.lines {
            for unit in 0..copy.units {
                let offset = line * copy.line_step + unit * copy.unit_size();
                let local = PhysAddr(copy.local.0 + offset);
                let word = copy.rows.address(line * copy.units + unit);
                self.copy_word(copy.direction, (local, word), shared)?;
            }
        }
        Ok(())
    }

    fn copy_word(
        &mut self,
        direction: Direction,
        (local, word): (PhysAddr, u32),
        shared: &mut Memory,
    ) -> Result<(), Fault> {
        if direction == Direction::WordsIn {
            let bytes = self.memory(local, shared)?.read(local)?;
            let mut memory = self.vme.memory.borrow_mut();
            return memory
                .set_word(word, u32::from_le_bytes(bytes))
                .ok_or(absent(word));
        }
        let value = self.vme.memory.borrow().word(word).ok_or(absent(word))??;
        if direction == Direction::BytesOut && value != 0 {
            self.vme.dma.borrow_mut().warn_of_low_bits();
        }
        let memory = self.memory(local, shared)?;
        match direction {
            Direction::BytesOut => memory.write(local, [value as u8]),
            Direction::HalvesOut => memory.write(local, (value as u16).to_le_bytes()),
            Direction::WordsIn | Direction::WordsOut => memory.write(local, value.to_le_bytes()),
        }
    }
}

pub(super) fn absent(address: u32) -> Fault {
    unsupported("a word at the VME address", address)
}
