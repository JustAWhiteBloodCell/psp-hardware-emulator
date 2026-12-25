//! The channel of `DMACplus` that changes video pictures to RGB.
//! See docs/hardware/display.md#color-conversion.

mod picture;

use crate::{
    color_conversion::picture::{Format, Matrix, Picture, Size},
    device::Device,
    dma_copy::Interrupts,
    dma_descriptor::{LINE, physical},
    fault::Fault,
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};
use std::{cell::Cell, rc::Rc};

const DEVICE: &str = "color conversion";
const NUMBER: u32 = 1;

const SIZE: usize = 0x20 / 4;
const DESTINATION: usize = 0x24 / 4;
const FORMAT: usize = 0x2C / 4;
const MATRIX: usize = 0x30 / 4;
const LEVELS: usize = 0x3C / 4;
const REGISTERS: usize = LEVELS + 1;
const CONTROL: u32 = 0x40;

/// The only start value of the driver.
const START: u32 = 0xD;
const ENABLE: u32 = 1;

pub struct ColorConversion {
    registers: [u32; REGISTERS],
    control: u32,
    is_complete: Rc<Cell<bool>>,
}

impl ColorConversion {
    #[must_use]
    pub fn new(interrupts: &mut Interrupts) -> Self {
        Self {
            registers: [0; REGISTERS],
            control: 0,
            is_complete: interrupts.connect(NUMBER, DEVICE),
        }
    }

    fn register(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        let is_aligned = offset.is_multiple_of(4);
        self.registers
            .get_mut(offset as usize / 4)
            .filter(|_| is_aligned)
            .ok_or(Fault::Register {
                device: DEVICE,
                offset,
            })
    }

    fn run(&self, memory: &mut Memory) -> Result<(), Fault> {
        let size = self.parse(SIZE, "the size and the mode", Size::parse)?;
        let format = self.parse(FORMAT, "the format", Format::parse)?;
        if format.stride < size.pixels_in_line() {
            return Err(unsupported("the format", self.registers[FORMAT]));
        }
        let rows = std::array::from_fn(|row| self.registers[MATRIX + row]);
        let matrix = self.parse(LEVELS, "the levels", |levels| Matrix::parse(rows, levels))?;
        let buffers = std::array::from_fn(|index| physical(self.registers[index]));
        let lines = Picture::load(memory, buffers, size)?.convert(&matrix, format.pixel);

        let line_size = size.pixels_in_line() * format.pixel.size();
        let stride = (format.stride * format.pixel.size()) as u32;
        let mut address = physical(self.registers[DESTINATION]);
        for line in lines.chunks_exact(line_size) {
            memory.slice_mut(address, line_size)?.copy_from_slice(line);
            address.0 = address.0.wrapping_add(stride);
        }
        Ok(())
    }

    fn parse<T>(
        &self,
        index: usize,
        what: &'static str,
        parse: impl Fn(u32) -> Option<T>,
    ) -> Result<T, Fault> {
        let value = self.registers[index];
        parse(value).ok_or(unsupported(what, value))
    }
}

impl Device for ColorConversion {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            CONTROL => Ok(self.control),
            _ => self.register(offset).copied(),
        }
    }

    fn write(&mut self, offset: u32, value: u32, memory: &mut Memory) -> Result<(), Fault> {
        if offset != CONTROL {
            let register = self.register(offset)?;
            if value & !known_bits(offset as usize / 4) != 0 {
                return Err(unsupported("the matrix value", value));
            }
            *register = value;
            return Ok(());
        }
        match value {
            0 => self.control = 0,
            START => {
                self.run(memory)?;
                self.control = START & !ENABLE;
                self.is_complete.set(true);
            }
            _ => return Err(unsupported("the control value", value)),
        }
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.is_complete.get() { LINE } else { 0 }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 2,
        };
        let Self {
            registers,
            control,
            is_complete,
        } = self;
        file.section(id, |section| {
            section.value(registers)?;
            section.value(control)?;
            let mut value = is_complete.get();
            section.value(&mut value)?;
            is_complete.set(value);
            Ok(())
        })
    }
}

/// A start examines the other registers.
const fn known_bits(index: usize) -> u32 {
    const THREE_NUMBERS: u32 = 0x3FFF_FFFF;
    match index {
        MATRIX..LEVELS => THREE_NUMBERS,
        LEVELS => 0x1FF,
        _ => u32::MAX,
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: DEVICE,
        what,
        value,
    }
}
