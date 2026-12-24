//! The controller of the UMD drive, with no disc. See docs/hardware/umd.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    warning::{Warning, Warnings},
};

const DEVICE: &str = "UMD controller";
const RESET: u32 = 0x08;
const COMMAND: u32 = 0x10;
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
const BUFFER_REGISTERS: usize = ((BUFFERS_END - BUFFERS) / 4) as usize;

const RESET_BITS: u32 = 1;
const SETTING_BITS: u32 = 1 << 2;
const INTERRUPT_BITS: u32 = 0xF_00F3;

/// The names say when the driver sends the commands. We do not know their work.
const AFTER_START: u32 = 0x101;
const AFTER_POWER_ON: u32 = 0x102;
const AFTER_RESET: u32 = 0x10B;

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
    warnings: Warnings,
}

/// All registers are 0 at the start.
impl Default for Umd {
    fn default() -> Self {
        Self {
            reset: 0,
            command: 0,
            interrupts: 0,
            enabled: 0,
            setting: 0,
            buffers: [0; BUFFER_REGISTERS],
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl Umd {
    /// The driver waits for the end of the first two commands, but not of the last one.
    fn start(&mut self, command: u32) -> Result<(), Fault> {
        match command {
            AFTER_START | AFTER_POWER_ON => self.interrupts |= COMMAND_END,
            AFTER_RESET => {}
            _ => return Err(unsupported("the command", command)),
        }
        self.command = command;
        self.warnings.add("did no work for command", command);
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
            MODE | STATE | ERROR => Ok(0),
            INTERRUPTS => Ok(self.interrupts),
            // The driver writes the value back with one more bit.
            CLEAR | DISABLE => Ok(0),
            ENABLE => Ok(self.enabled),
            SETTING => Ok(self.setting),
            _ => self.buffer(offset).copied(),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            RESET => self.reset = known(value, RESET_BITS)?,
            COMMAND => self.start(value)?,
            CLEAR => self.interrupts &= !known(value, INTERRUPT_BITS)?,
            ENABLE => self.enabled |= known(value, INTERRUPT_BITS)?,
            DISABLE => self.enabled &= !known(value, INTERRUPT_BITS)?,
            SETTING => self.setting = known(value, SETTING_BITS)?,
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
