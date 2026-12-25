//! Interface 1 of the Memory Stick controller, which has the WLAN chip.
//! See docs/hardware/memory-stick.md#interface-1

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "Memory Stick interface 1";
const CONTROL: u32 = 0x3C;
const DMA_REQUEST: u32 = 0x40;

/// There is no WLAN chip, so the two registers only keep their values.
#[derive(Default)]
pub struct Interface1 {
    control: u32,
    dma_request: u32,
}

impl Interface1 {
    /// The register and the bits that the driver sets before it uses the chip.
    fn register(&mut self, offset: u32) -> Result<(&mut u32, u32), Fault> {
        match offset {
            CONTROL => Ok((&mut self.control, 0x2020)),
            DMA_REQUEST => Ok((&mut self.dma_request, 0x0001_0420)),
            _ => Err(Fault::Register {
                device: DEVICE,
                offset,
            }),
        }
    }
}

impl Device for Interface1 {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.register(offset).map(|(register, _)| *register)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (register, bits) = self.register(offset)?;
        if value & !bits != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the register value",
                value,
            });
        }
        *register = value;
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            control,
            dma_request,
        } = self;
        file.section(id, |section| {
            section.value(control)?;
            section.value(dma_request)
        })
    }
}
