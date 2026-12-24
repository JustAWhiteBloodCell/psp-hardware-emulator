//! The audio output and input. See docs/hardware/audio.md.

use crate::{device::Device, fault::Fault, memory::Memory};

const DEVICE: &str = "audio";
const REGISTERS: usize = 0x54 / 4;

const POWER: u32 = 0x00;
const RUN: u32 = 0x04;
const DMA_REQUEST: u32 = 0x08;
const ACTIVE: u32 = 0x0C;
const OUTPUT_SELECT: u32 = 0x10;
const UNKNOWN_14: u32 = 0x14;
const UNKNOWN_18: u32 = 0x18;
const INTERRUPT_STATE: u32 = 0x1C;
const INTERRUPT_CLEAR: u32 = 0x20;
const INTERRUPT_ENABLE: u32 = 0x24;
const QUEUE_STATE: u32 = 0x28;
const QUEUE_RESET: u32 = 0x2C;
const RATE_1: u32 = 0x38;
const RATE_2: u32 = 0x3C;
const RATE_CONVERSION: u32 = 0x40;
const CONVERTED_RATE: u32 = 0x44;
const VOLUME: u32 = 0x50;
const OUTPUT_QUEUE: u32 = 0x60;
const CONVERTED_QUEUE: u32 = 0x70;

const CHANNELS: u32 = 7;
const OUTPUTS_HAVE_SPACE: u32 = 3 << 4;
const UNKNOWN_14_VALUE: u32 = 0x1208;
const RATE_44100: u32 = 0x80;
const RATE_48000: u32 = 0x100;

/// No channel can start yet. Thus no channel is active, the queues are empty, and there is no
/// interrupt.
#[derive(Default)]
pub struct Audio([u32; REGISTERS]);

impl Device for Audio {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            ACTIVE | INTERRUPT_STATE => Ok(0),
            QUEUE_STATE => Ok(OUTPUTS_HAVE_SPACE),
            INTERRUPT_CLEAR | QUEUE_RESET => Err(unknown_register(offset)),
            _ => {
                accepts(offset, 0)?;
                Ok(self.0[offset as usize / 4])
            }
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            RUN if value != 0 => return Err(unsupported("the start of the channels", value)),
            OUTPUT_QUEUE | CONVERTED_QUEUE => {
                return Err(unsupported("a sample in the queue at offset", offset));
            }
            _ => {}
        }
        if !accepts(offset, value)? {
            return Err(unsupported("the value of a register", value));
        }
        self.0[offset as usize / 4] = value;
        Ok(())
    }
}

/// Tells if we know the meaning of this value in a register that a program can write.
fn accepts(offset: u32, value: u32) -> Result<bool, Fault> {
    match offset {
        POWER => Ok(value <= 1),
        RUN | DMA_REQUEST | OUTPUT_SELECT | INTERRUPT_CLEAR | INTERRUPT_ENABLE | QUEUE_RESET => {
            Ok(value <= CHANNELS)
        }
        UNKNOWN_14 => Ok(value == UNKNOWN_14_VALUE),
        UNKNOWN_18 => Ok(value == 0),
        RATE_1 | RATE_2 => Ok(matches!(value, RATE_44100 | RATE_48000)),
        RATE_CONVERSION => Ok(matches!(value, 1 | 4)),
        CONVERTED_RATE | VOLUME => Ok(value <= 0xFFFF),
        _ => Err(unknown_register(offset)),
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
