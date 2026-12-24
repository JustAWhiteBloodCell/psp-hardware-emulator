//! The copies between the local RAM and the VME, which we do not have.
//! See docs/hardware/media-engine.md#dma-of-the-vme

use crate::{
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

const CONTROL_VALUE: u32 = 0x9B;
const SETTING_VALUE: u32 = 0x0001_031B;
const UNITS_VALUE: u32 = 0x7FF;
/// The start uses two blocks of 0x2000, in steps of 0x800.
const VME_ADDRESS_BITS: u32 = 0x9800;
/// The local RAM through its addresses without cache.
const LOCAL_ADDRESSES: std::ops::Range<u32> = 0x4000_0000..0x4020_0000;
const LINE: u64 = 1 << 5;

/// It accepts only the values from the start of the program.
pub(super) struct VmeDma {
    control: u32,
    has_local_address: bool,
    has_units: bool,
    is_complete: bool,
    warnings: Warnings,
}

impl Default for VmeDma {
    fn default() -> Self {
        Self {
            control: 0,
            has_local_address: false,
            has_units: false,
            is_complete: false,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl VmeDma {
    fn start(&mut self, command: u32) -> Result<(), Fault> {
        let is_known = match command {
            0x1D => self.has_local_address,
            0x21 => self.has_units,
            _ => false,
        };
        require(is_known, "the command", command)?;
        self.is_complete = true;
        self.warnings.add("copied nothing for command", command);
        Ok(())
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
                let is_known = LOCAL_ADDRESSES.contains(&value) && value.is_multiple_of(4);
                require(is_known, "the local address", value)?;
                self.has_local_address = true;
            }
            UNITS => {
                require(value == UNITS_VALUE, "the number of units", value)?;
                self.has_units = true;
            }
            VME_ADDRESS => require(value & !VME_ADDRESS_BITS == 0, "the VME address", value)?,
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
            version: 1,
        };
        let Self {
            control,
            has_local_address,
            has_units,
            is_complete,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(control)?;
            section.value(has_local_address)?;
            section.value(has_units)?;
            section.value(is_complete)?;
            section.value(warnings)
        })
    }
}

fn require(is_known: bool, what: &'static str, value: u32) -> Result<(), Fault> {
    if is_known {
        return Ok(());
    }
    Err(Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    })
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
