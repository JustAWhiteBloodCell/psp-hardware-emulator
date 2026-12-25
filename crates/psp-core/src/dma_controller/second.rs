//! The second controller, without its devices. See docs/hardware/dma-controller.md#emulation.

use super::{CHANNEL_CONFIGURATION, CHANNEL_SIZE, DmaController, ENABLE, FIRST_CHANNEL, STATE};
use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{StateError, StateFile},
};

const DEVICE: &str = "second DMA controller";
/// The names of its sections start with this text.
const SCOPE: &str = "second ";

/// It keeps its registers. No channel can start, so it never has an interrupt.
#[derive(Default)]
pub struct SecondDmaController(DmaController);

impl Device for SecondDmaController {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        self.0.read(offset)
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        let is_configuration =
            offset >= FIRST_CHANNEL && offset % CHANNEL_SIZE == CHANNEL_CONFIGURATION;
        if is_configuration && value & ENABLE != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "the start of a channel with the configuration",
                value,
            });
        }
        self.0.write(offset, value, memory)
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        file.scope(SCOPE, |file| {
            if file.is_without(STATE) {
                self.0 = DmaController::default();
                return Ok(());
            }
            self.0.state(file)
        })
    }
}
