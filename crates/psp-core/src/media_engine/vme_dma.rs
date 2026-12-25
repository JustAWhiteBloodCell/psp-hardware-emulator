//! The registers of the DMA of the VME. See docs/hardware/media-engine.md#dma-of-the-vme

use super::{
    vme_copy::{Copy, Direction, Rows},
    vme_transfer::Transfer,
};
use crate::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "VME DMA";
const CONTROL: u32 = 0x00;
const SETTING: u32 = 0x04;
const COMMAND: u32 = 0x08;
const LOCAL_ADDRESS: u32 = 0x10;
const UNITS: u32 = 0x14;
const VME_ADDRESS: u32 = 0x18;
const BUFFERS: u32 = 0x1C;
const LINE_STEP: u32 = 0x20;
const ROW: u32 = 0x24;
const STEPS: u32 = 0x28;
const VALUE: u32 = 0x2C;

const CONTROL_VALUE: u32 = 0x9B;
const SETTING_VALUE: u32 = 0x0001_031B;
const HALF_WORD: u32 = 0xFFFF;
/// Three more buffers in each group.
const BUFFER_BITS: u32 = 0xEE;
const VALUE_BITS: u32 = 0x00FF_FFFF;
/// The program uses each memory through its addresses without cache.
const WITHOUT_CACHE: u32 = 0x4000_0000;
const PHYSICAL_BITS: u32 = 0x1FFF_FFFF;
const LINE: u64 = 1 << 5;

const LOAD_AND_RUN: u32 = 0x1D;
const FILL: u32 = 0x20;
const CLEAR: u32 = 0x21;
const COPY_TO_VME: u32 = 0x40;
const COPY_ROWS_TO_VME: u32 = 0x50;
const COPY_ROWS_FROM_VME: u32 = 0x58;
const COPY_HALVES_FROM_VME: u32 = 0x5A;

/// It accepts only the values that the program uses. The Media Engine does the transfer after
/// the instruction, because a device cannot see the main RAM.
pub(super) struct VmeDma {
    control: u32,
    local_address: Option<u32>,
    units: Option<u32>,
    vme_address: Option<u32>,
    buffers: u32,
    line_step: Option<u32>,
    row: Option<u32>,
    steps: Option<u32>,
    value: Option<u32>,
    /// The command that did not start yet.
    command: Option<u32>,
    is_complete: bool,
    warnings: Warnings,
}

impl Default for VmeDma {
    fn default() -> Self {
        Self {
            control: 0,
            local_address: None,
            units: None,
            vme_address: None,
            buffers: 0,
            line_step: None,
            row: None,
            steps: None,
            value: None,
            command: None,
            is_complete: false,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl VmeDma {
    /// The transfer that must occur now.
    pub(super) fn take_transfer(&mut self) -> Result<Option<Transfer>, Fault> {
        self.command
            .take()
            .map(|command| self.transfer(command))
            .transpose()
    }

    /// The Media Engine calls it after the transfer.
    pub(super) fn complete(&mut self, transfer: &Transfer) {
        if matches!(transfer, Transfer::Configuration) {
            let what = "copied nothing for command";
            self.warnings.add(what, LOAD_AND_RUN);
        }
        self.is_complete = true;
    }

    fn start(&mut self, command: u32) -> Result<(), Fault> {
        require(self.command.is_none(), "a command before the end", command)?;
        self.transfer(command)?;
        self.command = Some(command);
        Ok(())
    }

    fn transfer(&self, command: u32) -> Result<Transfer, Fault> {
        let transfer = match command {
            LOAD_AND_RUN => self.local_address.map(|_| Transfer::Configuration),
            FILL => self.value.and_then(|value| self.fill(value)),
            CLEAR => self.fill(0),
            COPY_TO_VME => self.copy_block(),
            COPY_ROWS_TO_VME => self.copy_rows(Direction::WordsIn),
            COPY_ROWS_FROM_VME => self.copy_rows(Direction::WordsOut),
            COPY_HALVES_FROM_VME => self.copy_rows(Direction::HalvesOut),
            _ => return Err(unsupported("the command", command)),
        };
        let what = "the command without its parameters";
        let transfer = transfer.ok_or(unsupported(what, command))?;
        self.check(&transfer)?;
        Ok(transfer)
    }

    fn check(&self, transfer: &Transfer) -> Result<(), Fault> {
        match transfer {
            Transfer::Fill { count, .. } => {
                let is_known = *count <= HALF_WORD + 1;
                require(is_known, "the number of units", count - 1)
            }
            Transfer::Copy(copy) => {
                require(self.buffers == 0, "a copy with the buffers", self.buffers)?;
                copy.check()
            }
            Transfer::Configuration => {
                let what = "a configuration with the buffers";
                require(self.buffers == 0, what, self.buffers)
            }
        }
    }

    fn fill(&self, value: u32) -> Option<Transfer> {
        Some(Transfer::Fill {
            start: self.vme_address?,
            count: self.units?.saturating_add(1),
            buffers: self.buffers,
            value,
        })
    }

    fn copy_block(&self) -> Option<Transfer> {
        let rows = Rows::one_block(self.vme_address?);
        self.copy(Direction::WordsIn, 0, rows)
    }

    fn copy_rows(&self, direction: Direction) -> Option<Transfer> {
        let steps = self.steps?;
        let rows = Rows {
            start: self.vme_address?,
            words: self.row? + 1,
            step: steps & HALF_WORD,
            row_step: steps >> 16,
        };
        self.copy(direction, self.line_step?, rows)
    }

    fn copy(&self, direction: Direction, line_step: u32, rows: Rows) -> Option<Transfer> {
        let units = self.units?;
        Some(Transfer::Copy(Copy {
            direction,
            local: PhysAddr(self.local_address? & PHYSICAL_BITS),
            units: (units & HALF_WORD) + 1,
            lines: (units >> 16) + 1,
            line_step,
            rows,
        }))
    }
}

impl Device for VmeDma {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONTROL => Ok(self.control),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            CONTROL => {
                require(value == CONTROL_VALUE, "the control value", value)?;
                self.control = value;
            }
            SETTING => require(value == SETTING_VALUE, "the setting", value)?,
            COMMAND => self.start(value)?,
            LOCAL_ADDRESS => {
                let is_known = value & !PHYSICAL_BITS == WITHOUT_CACHE && value.is_multiple_of(4);
                require(is_known, "the local address", value)?;
                self.local_address = Some(value);
            }
            UNITS => self.units = Some(value),
            VME_ADDRESS => self.vme_address = Some(within(HALF_WORD, "the VME address", value)?),
            BUFFERS => self.buffers = within(BUFFER_BITS, "the buffers", value)?,
            LINE_STEP => {
                self.line_step = Some(within(HALF_WORD, "the step between two lines", value)?);
            }
            ROW => self.row = Some(within(HALF_WORD, "the number of words in a row", value)?),
            STEPS => self.steps = Some(value),
            VALUE => self.value = Some(within(VALUE_BITS, "the fill value", value)?),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    /// The line stays active after the first transfer.
    fn interrupts(&self) -> u64 {
        if self.is_complete { LINE } else { 0 }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self {
            control,
            local_address,
            units,
            vme_address,
            buffers,
            line_step,
            row,
            steps,
            value,
            command,
            is_complete,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(control)?;
            for register in [
                local_address,
                units,
                vme_address,
                value,
                command,
                line_step,
                row,
                steps,
            ] {
                section.value(register)?;
            }
            section.value(buffers)?;
            section.value(is_complete)?;
            section.value(warnings)
        })
    }
}

fn within(bits: u32, what: &'static str, value: u32) -> Result<u32, Fault> {
    require(value & !bits == 0, what, value)?;
    Ok(value)
}

pub(super) fn require(is_known: bool, what: &'static str, value: u32) -> Result<(), Fault> {
    if is_known {
        return Ok(());
    }
    Err(unsupported(what, value))
}

pub(super) fn unsupported(what: &'static str, value: u32) -> Fault {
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
