//! Joins the interrupt lines into one signal for the CPU. See docs/hardware/interrupts.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "interrupt controller";
const ACTIVE: u32 = 0x00;
const FLAGS: u32 = 0x04;
const MASK: u32 = 0x08;
const BANK_SIZE: u32 = 0x10;

const STATE: SectionId = SectionId {
    name: DEVICE,
    version: 2,
};
/// An emulator with this version had no third bank, so the mask of that bank was not in use.
const OLD_STATE: SectionId = SectionId {
    version: 1,
    ..STATE
};

/// The controller holds these interrupts until the program clears them.
const HELD: u64 = 1 << 30 | 1 << 31;

/// Bit N of the third bank is this interrupt.
const THIRD_BANK: [u32; 4] = [38, 39, 46, 47];

/// Bit N of each field of 64 bits is interrupt N.
#[derive(Default)]
pub struct InterruptController {
    lines: u64,
    held: u64,
    mask: u64,
    third_mask: u32,
}

impl InterruptController {
    /// The machine gives the lines of all devices after each step.
    pub fn set_lines(&mut self, lines: u64) {
        self.held |= lines & !self.lines & HELD;
        self.lines = lines;
    }

    /// Tells if `set_lines` with these lines changes nothing.
    pub fn has_lines(&self, lines: u64) -> bool {
        self.lines == lines
    }

    /// The signal to the CPU.
    pub fn is_active(&self) -> bool {
        self.active() != 0 || self.third_active() != 0
    }

    fn flags(&self) -> u64 {
        self.lines & !HELD | self.held
    }

    fn active(&self) -> u64 {
        self.flags() & self.mask
    }

    fn third_flags(&self) -> u32 {
        let bits = THIRD_BANK.into_iter().enumerate();
        bits.fold(0, |flags, (bit, interrupt)| {
            flags | ((self.lines >> interrupt & 1) as u32) << bit
        })
    }

    fn third_active(&self) -> u32 {
        self.third_flags() & self.third_mask
    }

    fn read_third(&self, offset: u32) -> Result<u32, Fault> {
        match offset % BANK_SIZE {
            ACTIVE => Ok(self.third_active()),
            FLAGS => Ok(self.third_flags()),
            MASK => Ok(self.third_mask),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write_third(&mut self, offset: u32, value: u32) -> Result<(), Fault> {
        let fault = |what| Fault::Unsupported {
            device: DEVICE,
            what,
            value,
        };
        match offset % BANK_SIZE {
            ACTIVE if value != 0 => Err(fault("clear value")),
            ACTIVE => Ok(()),
            MASK if value >> THIRD_BANK.len() != 0 => Err(fault("mask of the third bank")),
            MASK => {
                self.third_mask = value;
                Ok(())
            }
            _ => Err(unknown_register(offset)),
        }
    }

    fn clear(&mut self, bits: u64, value: u32) -> Result<(), Fault> {
        if bits & !HELD != 0 {
            return Err(Fault::Unsupported {
                device: DEVICE,
                what: "clear value",
                value,
            });
        }
        self.held &= !bits;
        Ok(())
    }
}

impl Device for InterruptController {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        if offset / BANK_SIZE == 2 {
            return self.read_third(offset);
        }
        let (shift, register) = bank(offset)?;
        let value = match register {
            ACTIVE => self.active(),
            FLAGS => self.flags(),
            MASK => self.mask,
            _ => return Err(unknown_register(offset)),
        };
        Ok((value >> shift) as u32)
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        if offset / BANK_SIZE == 2 {
            return self.write_third(offset, value);
        }
        let (shift, register) = bank(offset)?;
        let bits = u64::from(value) << shift;
        match register {
            ACTIVE => self.clear(bits, value)?,
            MASK => self.mask = self.mask & !(0xFFFF_FFFF << shift) | bits,
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            lines,
            held,
            mask,
            third_mask,
        } = self;
        let without_third_bank = file.has_version(OLD_STATE);
        let id = if without_third_bank { OLD_STATE } else { STATE };
        file.section(id, |section| {
            section.value(lines)?;
            section.value(held)?;
            section.value(mask)?;
            if without_third_bank {
                *third_mask = 0;
                return Ok(());
            }
            section.value(third_mask)
        })
    }
}

/// Returns the first interrupt of one of the first two banks, and the register in it.
fn bank(offset: u32) -> Result<(u32, u32), Fault> {
    match offset / BANK_SIZE {
        number @ 0..=1 => Ok((number * 32, offset % BANK_SIZE)),
        _ => Err(unknown_register(offset)),
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
