//! The registers of the unit for variable lengths.
//! See docs/hardware/media-engine.md#unit-for-variable-lengths

use super::vme_decode::{Codes, Signs, Tables};
use crate::{
    address::PhysAddr,
    device::Device,
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

const DEVICE: &str = "unit for variable lengths";
pub(super) const SIZE: u32 = 0x40;
const CONTROL: u32 = 0x00;
const COUNT: u32 = 0x04;
const GROUP: u32 = 0x08;
const IN_SYMBOL: u32 = 0x0C;
const BITS: u32 = 0x10;
const LONGEST: u32 = 0x14;
const ALWAYS_0: [u32; 2] = [0x18, 0x2C];
const DATA: u32 = 0x1C;
const POSITION: u32 = 0x20;
const SYMBOLS: u32 = 0x24;
const LENGTHS: u32 = 0x28;
const RESULT: u32 = 0x30;
const BUFFER_STEP: u32 = 0x3C;

const NO_START: u32 = 0;
const START_WITH_SIGN: u32 = 0x0001_05C1;
const START_WITH_SIGN_BITS: u32 = 0x0001_06C1;
const ERROR: u32 = 1 << 1;
/// The bits of a symbol, which is one byte.
const SYMBOL_BITS: u32 = 8;
const LONGEST_CODE: u32 = 16;
const WITHOUT_CACHE: u32 = 0x4000_0000;
const PHYSICAL_BITS: u32 = 0x1FFF_FFFF;
/// The first group of buffers, with 4 bytes for each value and four values in a row.
const RESULTS: std::ops::Range<u32> = 0x4400_0000..0x4400_8000;
const ALL_RESULTS: u32 = 0x2000;
const REGISTERS: usize = SIZE as usize / 4;

/// The Media Engine does the work after the instruction, as for the DMA of the VME.
pub(super) struct VmeCodes {
    /// The values that the program wrote, one for each offset.
    registers: [Option<u32>; REGISTERS],
    /// The control value of the start that did not occur yet.
    start: Option<u32>,
    has_error: bool,
    warnings: Warnings,
}

impl Default for VmeCodes {
    fn default() -> Self {
        Self {
            registers: [None; REGISTERS],
            start: None,
            has_error: false,
            warnings: Warnings::new(DEVICE),
        }
    }
}

impl VmeCodes {
    /// The codes that the unit must read now.
    pub(super) fn take_codes(&mut self) -> Result<Option<Codes>, Fault> {
        self.start
            .take()
            .map(|control| self.codes(control))
            .transpose()
    }

    /// The new position in the data, or nothing after an error.
    pub(super) fn complete(&mut self, position: Option<u32>) {
        if position.is_some() {
            self.registers[index(POSITION)] = position;
        } else {
            self.has_error = true;
            self.warnings.add("found a symbol without a length", 0);
        }
    }

    fn control(&mut self, value: u32) -> Result<(), Fault> {
        require(self.start.is_none(), "a start before the end", value)?;
        self.has_error = false;
        if value != NO_START {
            self.codes(value)?;
            self.start = Some(value);
        }
        Ok(())
    }

    fn codes(&self, control: u32) -> Result<Codes, Fault> {
        let signs = match control {
            START_WITH_SIGN => Signs::InSymbol,
            START_WITH_SIGN_BITS => Signs::AfterSymbol,
            _ => return Err(unsupported("the control value", control)),
        };
        let codes = Codes {
            signs,
            count: self.value(COUNT)?,
            group: self.value(GROUP)?,
            in_symbol: self.value(IN_SYMBOL)?,
            bits: self.value(BITS)?,
            tables: Tables {
                longest: self.value(LONGEST)?,
                symbols: self.address(SYMBOLS)?,
                lengths: self.address(LENGTHS)?,
            },
            data: self.address(DATA)?,
            position: self.value(POSITION)?,
            result: (self.value(RESULT)? - RESULTS.start) / 4,
        };
        for offset in ALWAYS_0.into_iter().chain([BUFFER_STEP]) {
            self.value(offset)?;
        }
        check(&codes)?;
        Ok(codes)
    }

    fn value(&self, offset: u32) -> Result<u32, Fault> {
        self.registers[index(offset)].ok_or(unsupported("a start without the register", offset))
    }

    fn address(&self, offset: u32) -> Result<PhysAddr, Fault> {
        Ok(PhysAddr(self.value(offset)? & PHYSICAL_BITS))
    }
}

fn index(offset: u32) -> usize {
    offset as usize / 4
}

fn check(codes: &Codes) -> Result<(), Fault> {
    let symbol_bits = codes.in_symbol * codes.bits;
    let what = "a symbol with this number of bits";
    require(symbol_bits <= SYMBOL_BITS, what, symbol_bits)?;
    let is_complete = codes.count.is_multiple_of(codes.group * codes.in_symbol);
    let what = "a part of a group in the number of values";
    require(is_complete, what, codes.count)
}

/// Accepts only the values that the tables of the program use.
fn check_register(offset: u32, value: u32) -> Result<(), Fault> {
    let is_small_power = matches!(value, 1 | 2 | 4);
    let (is_known, what) = match offset {
        COUNT => ((1..=ALL_RESULTS).contains(&value), "the number of values"),
        GROUP => (is_small_power, "the size of a group"),
        IN_SYMBOL => (is_small_power, "the number of values in a symbol"),
        BITS => ((1..=SYMBOL_BITS).contains(&value), "the bits of a value"),
        LONGEST => ((1..=LONGEST_CODE).contains(&value), "the longest code"),
        0x18 => (value == 0, "the value of offset 0x18"),
        0x2C => (value == 0, "the value of offset 0x2C"),
        DATA | SYMBOLS | LENGTHS => (value & !PHYSICAL_BITS == WITHOUT_CACHE, "the address"),
        POSITION => return Ok(()),
        RESULT => {
            let is_known = RESULTS.contains(&value) && value.is_multiple_of(16);
            (is_known, "the address of the result")
        }
        BUFFER_STEP => (value == 0x2000, "the step between two buffers"),
        _ => return Err(unknown_register(offset)),
    };
    require(is_known, what, value)
}

impl Device for VmeCodes {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONTROL => Ok(if self.has_error { ERROR } else { 0 }),
            POSITION => self.value(POSITION),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        if offset == CONTROL {
            return self.control(value);
        }
        check_register(offset, value)?;
        self.registers[index(offset)] = Some(value);
        Ok(())
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            registers,
            start,
            has_error,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(registers)?;
            for (offset, value) in (0..).step_by(4).zip(registers.iter()) {
                let is_known = value.is_none_or(|value| check_register(offset, value).is_ok());
                section.check(is_known, "a register of the unit for variable lengths")?;
            }
            section.value(start)?;
            section.value(has_error)?;
            section.value(warnings)
        })
    }
}

fn require(is_known: bool, what: &'static str, value: u32) -> Result<(), Fault> {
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
