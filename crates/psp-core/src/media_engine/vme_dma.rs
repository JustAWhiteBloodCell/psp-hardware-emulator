//! The registers of the DMA of the VME. See docs/hardware/media-engine.md#dma-of-the-vme

use super::vme_transfer::Transfer;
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

/// It accepts only the values that the program uses. The Media Engine does the transfer after
/// the instruction, because a device cannot see the main RAM.
pub(super) struct VmeDma {
    control: u32,
    local_address: Option<u32>,
    units: Option<u32>,
    vme_address: Option<u32>,
    buffers: u32,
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
            COPY_TO_VME => self.copy_to_vme(),
            _ => return Err(unsupported("the command", command)),
        };
        let what = "the command without its parameters";
        let transfer = transfer.ok_or(unsupported(what, command))?;
        let can_use_buffers = matches!(transfer, Transfer::Fill { .. });
        let is_known = can_use_buffers || self.buffers == 0;
        require(is_known, "a copy with the buffers", self.buffers)?;
        Ok(transfer)
    }

    fn fill(&self, value: u32) -> Option<Transfer> {
        Some(Transfer::Fill {
            start: self.vme_address?,
            count: self.units? + 1,
            buffers: self.buffers,
            value,
        })
    }

    fn copy_to_vme(&self) -> Option<Transfer> {
        Some(Transfer::CopyToVme {
            from: PhysAddr(self.local_address? & PHYSICAL_BITS),
            start: self.vme_address?,
            count: self.units? + 1,
        })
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
            UNITS => self.units = Some(within(HALF_WORD, "the number of units", value)?),
            VME_ADDRESS => self.vme_address = Some(within(HALF_WORD, "the VME address", value)?),
            BUFFERS => self.buffers = within(BUFFER_BITS, "the buffers", value)?,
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
            value,
            command,
            is_complete,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(control)?;
            for register in [local_address, units, vme_address, value, command] {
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
