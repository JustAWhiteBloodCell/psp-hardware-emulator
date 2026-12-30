//! The registers of the DMA of the VME. See docs/hardware/media-engine.md#dma-of-the-vme

use super::{
    configuration::{self, Part},
    copy::{Copy, Direction, Rows},
    transfer::Transfer,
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

/// The first one is for the start. The others come after the end of a transfer.
/// See docs/hardware/media-engine.md#control-register
const CONTROL_VALUES: [u32; 4] = [0x9B, 0x82, 0x88, 0x90];
/// The program selects one of them from the clocks. See docs/hardware/media-engine.md
const SETTING_VALUES: [u32; 2] = [0x0000_031B, 0x0001_031B];
const HALF_WORD: u32 = 0xFFFF;
/// Three more buffers in each group.
const BUFFER_BITS: u32 = 0xEE;
const VALUE_BITS: u32 = 0x00FF_FFFF;
/// The program uses each memory through its addresses without cache.
const WITHOUT_CACHE: u32 = 0x4000_0000;
const PHYSICAL_BITS: u32 = 0x1FFF_FFFF;
const LINE: u64 = 1 << 5;

const LOAD_PART: u32 = 0x04;
const LOAD: u32 = 0x05;
const RUN: u32 = 0x18;
const COPY_CONFIGURATION: u32 = 0x03;
const SELECT_CONFIGURATION: u32 = 0x08;
const LOAD_AND_RUN: u32 = 0x1D;
const FILL: u32 = 0x20;
const CLEAR: u32 = 0x21;
const COPY_TO_VME: u32 = 0x40;
const COPY_FROM_VME: u32 = 0x48;
const COPY_ROWS_TO_VME: u32 = 0x50;
const COPY_ROWS_FROM_VME: u32 = 0x58;
const COPY_HALVES_FROM_VME: u32 = 0x5A;
const COPY_BYTES_FROM_VME: u32 = 0x5B;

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
        if matches!(transfer, Transfer::LoadAndRun(_)) {
            let what = "did not run the configuration of command";
            self.warnings.add(what, LOAD_AND_RUN);
        }
        self.is_complete = true;
    }

    /// The low bits are a guess. See docs/hardware/media-engine.md#copies-with-lines
    pub(super) fn warn_of_low_bits(&mut self) {
        let what = "copied only the low 8 bits of a word that is not 0, for command";
        self.warnings.add(what, COPY_BYTES_FROM_VME);
    }

    /// See docs/hardware/vme.md#what-the-uses-tell-about-the-operations
    pub(super) fn warn_of_guesses(&mut self, operations: &[u32]) {
        for &operation in operations {
            let what = "the result is a guess for the VME operation";
            self.warnings.add(what, operation);
        }
    }

    fn start(&mut self, command: u32) -> Result<(), Fault> {
        require(self.command.is_none(), "a command before the end", command)?;
        self.transfer(command)?;
        self.command = Some(command);
        Ok(())
    }

    fn transfer(&self, command: u32) -> Result<Transfer, Fault> {
        let transfer = match command {
            RUN => Some(Transfer::Run),
            LOAD_PART => self.part().map(Transfer::Load),
            LOAD => self.local().map(Part::complete).map(Transfer::Load),
            LOAD_AND_RUN => self.local().map(Transfer::LoadAndRun),
            COPY_CONFIGURATION => Some(Transfer::CopyConfiguration),
            SELECT_CONFIGURATION => Some(Transfer::SelectConfiguration),
            FILL => self.value.and_then(|value| self.fill(value)),
            CLEAR => self.fill(0),
            COPY_TO_VME => self.copy_block(Direction::WordsIn),
            COPY_FROM_VME => self.copy_block(Direction::WordsOut),
            COPY_ROWS_TO_VME => self.copy_rows(Direction::WordsIn),
            COPY_ROWS_FROM_VME => self.copy_rows(Direction::WordsOut),
            COPY_HALVES_FROM_VME => self.copy_rows(Direction::HalvesOut),
            COPY_BYTES_FROM_VME => self.copy_rows(Direction::BytesOut),
            _ => return Err(unsupported("the command", command)),
        };
        let what = "the command without its parameters";
        let transfer = transfer.ok_or(unsupported(what, command))?;
        self.check(&transfer)?;
        self.check_local_address(command)?;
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
            Transfer::Load(part) => {
                let is_known = part.end() <= configuration::COUNT;
                let what = "a part of the configuration with the end";
                require(is_known, what, part.end())?;
                self.check_no_buffers()
            }
            Transfer::LoadAndRun(_)
            | Transfer::Run
            | Transfer::SelectConfiguration
            | Transfer::CopyConfiguration => self.check_no_buffers(),
        }
    }

    fn check_no_buffers(&self) -> Result<(), Fault> {
        let what = "a configuration with the buffers";
        require(self.buffers == 0, what, self.buffers)
    }

    /// Only a copy of halves can start between two words.
    fn check_local_address(&self, command: u32) -> Result<(), Fault> {
        let has_words = self.local_address.is_none_or(|at| at.is_multiple_of(4));
        let uses_address = !matches!(
            command,
            FILL | CLEAR | RUN | COPY_CONFIGURATION | SELECT_CONFIGURATION
        );
        let is_known = has_words || !uses_address || command == COPY_HALVES_FROM_VME;
        let what = "the command with a local address of halves";
        require(is_known, what, command)
    }

    fn local(&self) -> Option<PhysAddr> {
        let address = self.local_address?;
        Some(PhysAddr(address & PHYSICAL_BITS))
    }

    fn part(&self) -> Option<Part> {
        Some(Part {
            from: self.local()?,
            first: self.vme_address?,
            count: self.units?.saturating_add(1),
        })
    }

    fn fill(&self, value: u32) -> Option<Transfer> {
        Some(Transfer::Fill {
            start: self.vme_address?,
            count: self.units?.saturating_add(1),
            buffers: self.buffers,
            value,
        })
    }

    fn copy_block(&self, direction: Direction) -> Option<Transfer> {
        let rows = Rows::one_block(self.vme_address?);
        self.copy(direction, 0, rows)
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
            local: self.local()?,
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
        check_register(offset, value)?;
        match offset {
            CONTROL => self.control = value,
            COMMAND => self.start(value)?,
            LOCAL_ADDRESS => self.local_address = Some(value),
            UNITS => self.units = Some(value),
            VME_ADDRESS => self.vme_address = Some(value),
            BUFFERS => self.buffers = value,
            LINE_STEP => self.line_step = Some(value),
            ROW => self.row = Some(value),
            STEPS => self.steps = Some(value),
            VALUE => self.value = Some(value),
            // The setting changes no transfer.
            _ => {}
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
            for (offset, register) in [
                (LOCAL_ADDRESS, local_address),
                (UNITS, units),
                (VME_ADDRESS, vme_address),
                (VALUE, value),
                (COMMAND, command),
                (LINE_STEP, line_step),
                (ROW, row),
                (STEPS, steps),
            ] {
                section.value(register)?;
                let is_known = register.is_none_or(|value| check_register(offset, value).is_ok());
                section.check(is_known, "a register of the DMA")?;
            }
            section.value(buffers)?;
            let is_known = check_register(BUFFERS, *buffers).is_ok();
            section.check(is_known, "a register of the DMA")?;
            section.value(is_complete)?;
            section.value(warnings)
        })
    }
}

/// Accepts only the values that the program uses. `start` examines the command.
fn check_register(offset: u32, value: u32) -> Result<(), Fault> {
    let is_within = |bits: u32| value & !bits == 0;
    let (is_known, what) = match offset {
        CONTROL => (CONTROL_VALUES.contains(&value), "the control value"),
        SETTING => (SETTING_VALUES.contains(&value), "the setting"),
        LOCAL_ADDRESS => {
            let is_known = value & !PHYSICAL_BITS == WITHOUT_CACHE && value.is_multiple_of(2);
            (is_known, "the local address")
        }
        VME_ADDRESS => (is_within(HALF_WORD), "the VME address"),
        BUFFERS => (is_within(BUFFER_BITS), "the buffers"),
        LINE_STEP => (is_within(HALF_WORD), "the step between two lines"),
        ROW => (is_within(HALF_WORD), "the number of words in a row"),
        VALUE => (is_within(VALUE_BITS), "the fill value"),
        COMMAND | UNITS | STEPS => return Ok(()),
        _ => return Err(unknown_register(offset)),
    };
    require(is_known, what, value)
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
