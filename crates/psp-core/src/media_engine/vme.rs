use super::{vme_codes::VmeCodes, vme_dma::VmeDma, vme_memory::VmeMemory};
use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "VME";
const RESET: u32 = 0x10;

/// The parts that work together. The bus has the other handle of each one.
#[derive(Default)]
pub(super) struct Vme {
    pub(super) memory: Rc<RefCell<VmeMemory>>,
    pub(super) dma: Rc<RefCell<VmeDma>>,
    pub(super) codes: Rc<RefCell<VmeCodes>>,
}

/// The control registers of the coprocessor for sound and video, which we do not have.
/// See docs/hardware/media-engine.md#emulation
#[derive(Default)]
pub(super) struct VmeControl;

impl Device for VmeControl {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            // The reset is complete.
            RESET => Ok(0),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let known = match offset {
            RESET => return Ok(()),
            0x30 => 8,
            0x40 => 2,
            0x70 => 1,
            _ => return Err(unknown_register(offset)),
        };
        if value == known {
            return Ok(());
        }
        Err(Fault::Unsupported {
            device: DEVICE,
            what: "the start value",
            value,
        })
    }

    fn state(&mut self, _: &mut StateFile<'_>) -> Result<(), StateError> {
        // It keeps no value.
        let Self = self;
        Ok(())
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
