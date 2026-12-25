//! The controller of the UMD drive. See docs/hardware/umd.md.

use crate::{
    address::PhysAddr,
    ata_drive::{self, AtaDrive},
    device::Device,
    disc::{Region, SECTOR_SIZE},
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "UMD controller";
const RESET: u32 = 0x08;
const COMMAND: u32 = 0x10;
const CANCEL: u32 = 0x14;
const MODE: u32 = 0x18;
const STATE: u32 = 0x1C;
const INTERRUPTS: u32 = 0x20;
const CLEAR: u32 = 0x24;
const ENABLE: u32 = 0x28;
const DISABLE: u32 = 0x2C;
const ERROR: u32 = 0x30;
const SETTING: u32 = 0x38;
const BUFFERS: u32 = 0x40;
const BUFFERS_END: u32 = 0x90;
const SIZE: u32 = 0x90;
const CONNECT: u32 = 0x94;
const BUFFER_REGISTERS: usize = ((BUFFERS_END - BUFFERS) / 4) as usize;

/// Four pairs of an address and a length. The other pairs are inputs.
const OUTPUT_REGISTERS: usize = 8;

const RESET_BITS: u32 = 1;
const CONNECT_BITS: u32 = 1;
const SETTING_BITS: u32 = 1 << 2;
const INTERRUPT_BITS: u32 = 0xF_00F3;

/// The names say when the driver sends the commands. We do not know their work.
const AFTER_START: u32 = 0x101;
const AFTER_POWER_ON: u32 = 0x102;
const AFTER_RESET: u32 = 0x10B;
/// See docs/hardware/umd.md#authentication
const BEFORE_CHECK: [u32; 3] = [0x103, 0x104, 0x105];
const CHECK_DISC: u32 = 0x108;
const AFTER_CHECK: u32 = 0x109;
/// See docs/hardware/umd.md#sectors
const READ_SECTORS: u32 = 0x10A;

/// The memory gets only 2048 bytes of each sector.
const SECTOR_TRANSFER_SIZE: usize = 2064;
/// See docs/hardware/umd.md#sectors
const NOT_IN_ADDRESS: u32 = 0b11;
const CHECK_SIZE: usize = 8 * SECTOR_SIZE;

const COMMAND_END: u32 = 1;
const INTERRUPT_LINE: u64 = 1 << 6;

pub struct Umd {
    reset: u32,
    command: u32,
    interrupts: u32,
    enabled: u32,
    setting: u32,
    /// Pairs of an address and a length.
    buffers: [u32; BUFFER_REGISTERS],
    /// The size of the data from the drive.
    size: u32,
    drive: Rc<RefCell<AtaDrive>>,
    warnings: Warnings,
}

impl Umd {
    /// All registers are 0 at the start.
    pub fn new(drive: Rc<RefCell<AtaDrive>>) -> Self {
        Self {
            reset: 0,
            command: 0,
            interrupts: 0,
            enabled: 0,
            setting: 0,
            buffers: [0; BUFFER_REGISTERS],
            size: 0,
            drive,
            warnings: Warnings::new(DEVICE),
        }
    }

    /// The driver waits for the end of each command, but not of the one after a reset.
    fn start(&mut self, command: u32, memory: &mut Memory) -> Result<(), Fault> {
        match command {
            AFTER_START | AFTER_POWER_ON | AFTER_CHECK | AFTER_RESET => self.ignore(command),
            _ if BEFORE_CHECK.contains(&command) => self.ignore(command),
            CHECK_DISC => {
                let regions = self.drive.borrow_mut().send_disc_check();
                let data = regions.map(|regions| check_data(&regions));
                self.write_from_drive(command, data, memory)?;
                self.warnings.add("invented the data of command", command);
            }
            READ_SECTORS => {
                let data = self.drive.borrow_mut().send_sectors();
                self.write_from_drive(command, data, memory)?;
            }
            _ => return Err(unsupported("the command", command)),
        }
        if command != AFTER_RESET {
            self.interrupts |= COMMAND_END;
        }
        self.command = command;
        Ok(())
    }

    fn ignore(&mut self, command: u32) {
        self.warnings.add("did no work for command", command);
    }

    fn write_from_drive(
        &self,
        command: u32,
        data: Option<Vec<u8>>,
        memory: &mut Memory,
    ) -> Result<(), Fault> {
        let what = "the command without data from the drive";
        let data = data.ok_or(unsupported(what, command))?;
        if self.size as usize != data.len() / SECTOR_SIZE * SECTOR_TRANSFER_SIZE {
            return Err(unsupported("the size of the data", self.size));
        }
        self.write_output(&data, memory)
    }

    /// Fills the output buffers in sequence. Together they must have the size of the data.
    fn write_output(&self, mut data: &[u8], memory: &mut Memory) -> Result<(), Fault> {
        let (buffers, _) = self.buffers[..OUTPUT_REGISTERS].as_chunks();
        let size = buffers
            .iter()
            .fold(0, |size: u32, [_, length]| size.saturating_add(*length));
        if size as usize != data.len() {
            return Err(unsupported("the size of the buffers", size));
        }
        for &[at, length] in buffers.iter().filter(|[_, length]| *length != 0) {
            let (part, rest) = data.split_at(length as usize);
            memory
                .slice_mut(PhysAddr(at & !NOT_IN_ADDRESS), part.len())?
                .copy_from_slice(part);
            data = rest;
        }
        Ok(())
    }

    fn buffer(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        offset
            .checked_sub(BUFFERS)
            .and_then(|start| self.buffers.get_mut((start / 4) as usize))
            .ok_or(Fault::Register {
                device: DEVICE,
                offset,
            })
    }
}

impl Device for Umd {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            RESET => Ok(self.reset),
            COMMAND => Ok(self.command),
            // No command is active, and no command has an error.
            CANCEL | MODE | STATE | ERROR => Ok(0),
            INTERRUPTS => Ok(self.interrupts),
            // The driver writes the value back with one more bit.
            CLEAR | DISABLE => Ok(0),
            ENABLE => Ok(self.enabled),
            SETTING => Ok(self.setting),
            SIZE => Ok(self.size),
            _ => self.buffer(offset).copied(),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        match offset {
            RESET => self.reset = known(value, RESET_BITS)?,
            COMMAND => self.start(value, memory)?,
            CLEAR => self.interrupts &= !known(value, INTERRUPT_BITS)?,
            ENABLE => self.enabled |= known(value, INTERRUPT_BITS)?,
            DISABLE => self.enabled &= !known(value, INTERRUPT_BITS)?,
            SETTING => self.setting = known(value, SETTING_BITS)?,
            SIZE => self.size = value,
            // The drive is always connected.
            CONNECT => {
                known(value, CONNECT_BITS)?;
            }
            _ => *self.buffer(offset)? = value,
        }
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn interrupts(&self) -> u64 {
        if self.interrupts & self.enabled == 0 {
            0
        } else {
            INTERRUPT_LINE
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            reset,
            command,
            interrupts,
            enabled,
            setting,
            buffers,
            size,
            // The drive has its own slot.
            drive: _,
            warnings,
        } = self;
        file.saved_by(ata_drive::DEVICE);
        file.section(id, |section| {
            section.value(reset)?;
            section.value(command)?;
            section.value(interrupts)?;
            section.value(enabled)?;
            section.value(setting)?;
            section.value(buffers)?;
            section.value(size)?;
            section.value(warnings)
        })
    }
}

/// See docs/hardware/umd.md#authentication
fn check_data(regions: &[Region]) -> Vec<u8> {
    const COUNT: usize = 0x0C;
    const ENTRIES: usize = 0x28;
    const ENTRY_SIZE: usize = 24;
    let mut data = vec![0; CHECK_SIZE];
    let count = regions.len() as u32;
    data[COUNT..][..4].copy_from_slice(&count.to_le_bytes());
    let (entries, _) = data[ENTRIES..].as_chunks_mut::<ENTRY_SIZE>();
    for (entry, region) in entries.iter_mut().zip(regions) {
        entry[..4].copy_from_slice(&region.code.to_le_bytes());
        entry[4..8].copy_from_slice(&region.flags.to_le_bytes());
    }
    data
}

fn known(value: u32, bits: u32) -> Result<u32, Fault> {
    if value & !bits == 0 {
        Ok(value)
    } else {
        Err(unsupported("the register value", value))
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
