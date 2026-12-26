//! The timing of the LCD. See docs/hardware/display.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    raster::{Period, Raster},
    rate::Rate,
    saved_state::{SectionId, StateError, StateFile},
};

pub(crate) const DEVICE: &str = "LCD controller";
/// The registers that a program can read and write.
const REGISTERS: [std::ops::RangeInclusive<u32>; 3] = [0x00..=0x08, 0x10..=0x2C, 0x40..=0x50];
const STATE: SectionId = SectionId {
    name: DEVICE,
    version: 2,
};
/// Its copy of the lines is from the end of the vertical sync.
const OLD_STATE: SectionId = SectionId {
    version: 1,
    ..STATE
};

const CONTROL: u32 = 0x00;
const HORIZONTAL: u32 = 0x10;
const VERTICAL: u32 = 0x20;
const X_POSITION: u32 = 0x30;
const Y_POSITION: u32 = 0x34;

const CONTROL_ON: u32 = 3;
const VERTICAL_BLANK: u64 = 1 << 30;

/// The timing registers change the raster, but the picture always has the size of the LCD.
pub struct LcdController {
    registers: [u32; 0x54 / 4],
    raster: Raster,
    pixel_clock: Rate,
}

impl Default for LcdController {
    fn default() -> Self {
        Self {
            registers: Default::default(),
            raster: Raster::default(),
            // 9 MHz is 3/16 of 48 MHz.
            pixel_clock: Rate::new(3, 16),
        }
    }
}

impl LcdController {
    pub(crate) fn raster(&self) -> &Raster {
        &self.raster
    }

    fn register(&mut self, offset: u32) -> Result<&mut u32, Fault> {
        if REGISTERS.iter().any(|range| range.contains(&offset)) {
            Ok(&mut self.registers[offset as usize / 4])
        } else {
            Err(Fault::Register {
                device: DEVICE,
                offset,
            })
        }
    }

    fn period(&self, first: u32) -> Period {
        let register = |number| self.registers[first as usize / 4 + number];
        Period {
            back_porch: register(0),
            sync: register(1),
            front_porch: register(2),
            picture: register(3),
        }
    }

    fn is_on(&self) -> bool {
        self.registers[CONTROL as usize / 4] & CONTROL_ON == CONTROL_ON
    }
}

impl Device for LcdController {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            X_POSITION => Ok(self.raster.x),
            Y_POSITION => Ok(self.raster.y),
            _ => self.register(offset).copied(),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        *self.register(offset)? = value;
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        let is_blank = self.raster.y >= self.period(VERTICAL).picture;
        if self.is_on() && is_blank {
            VERTICAL_BLANK
        } else {
            0
        }
    }

    /// The line can change only when a line of the picture starts.
    fn cycles_to_event(&self) -> Option<u64> {
        if !self.is_on() {
            return None;
        }
        let (horizontal, vertical) = (self.period(HORIZONTAL), self.period(VERTICAL));
        let pixels = self.raster.pixels_to_next_line(&horizontal, &vertical)?;
        self.pixel_clock.cpu_cycles_until(pixels)
    }

    fn advance(&mut self, cycles: u32) {
        if self.is_on() {
            let pixels = self.pixel_clock.cycles(cycles);
            let (horizontal, vertical) = (self.period(HORIZONTAL), self.period(VERTICAL));
            self.raster.advance(pixels, &horizontal, &vertical);
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let is_old = file.has_version(OLD_STATE);
        let id = if is_old { OLD_STATE } else { STATE };
        let Self {
            registers,
            raster,
            pixel_clock,
        } = self;
        file.section(id, |section| {
            section.value(registers)?;
            section.value(raster)?;
            section.value(pixel_clock)
        })?;
        if is_old {
            let vertical = self.period(VERTICAL);
            self.raster.copy_lines_again(&vertical);
        }
        Ok(())
    }
}
