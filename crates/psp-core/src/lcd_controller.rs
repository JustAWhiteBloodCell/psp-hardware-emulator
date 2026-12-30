//! The timing of the LCD. See docs/hardware/display.md.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    raster::{Period, Raster},
    rate::Rate,
    saved_state::{SectionId, StateError, StateFile},
    warning::{Warning, Warnings},
};

pub(crate) const DEVICE: &str = "LCD controller";
/// The registers that a program can read and write.
const REGISTERS: [std::ops::RangeInclusive<u32>; 3] = [0x00..=0x08, 0x10..=0x2C, 0x40..=0x50];
const STATE: SectionId = SectionId {
    name: DEVICE,
    version: 3,
};
/// It does not tell who wrote the timing.
const STATE_WITHOUT_WARNINGS: SectionId = SectionId {
    version: 2,
    ..STATE
};
/// Its copy of the lines is also from the end of the vertical sync.
const OLDEST_STATE: SectionId = SectionId {
    version: 1,
    ..STATE
};

const CONTROL: u32 = 0x00;
const HORIZONTAL: u32 = 0x10;
const VERTICAL: u32 = 0x20;
const X_POSITION: u32 = 0x30;
const Y_POSITION: u32 = 0x34;

const TIMING: std::ops::RangeInclusive<u32> = HORIZONTAL..=0x2C;
/// The values after a reset are a guess. See docs/hardware/display.md#timing-after-a-reset
const START_TIMING: [u32; 8] = [41, 2, 2, 480, 2, 2, 10, 272];

const CONTROL_ON: u32 = 3;
const VERTICAL_BLANK: u64 = 1 << 30;

/// The timing registers change the raster, but the picture always has the size of the LCD.
pub struct LcdController {
    registers: [u32; 0x54 / 4],
    raster: Raster,
    pixel_clock: Rate,
    has_guest_timing: bool,
    warnings: Warnings,
}

impl Default for LcdController {
    fn default() -> Self {
        let mut registers = [0; 0x54 / 4];
        registers[HORIZONTAL as usize / 4..][..START_TIMING.len()].copy_from_slice(&START_TIMING);
        Self {
            registers,
            raster: Raster::default(),
            // 9 MHz is 3/16 of 48 MHz.
            pixel_clock: Rate::new(3, 16),
            has_guest_timing: false,
            warnings: Warnings::new(DEVICE),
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

    /// One warning is sufficient for all registers of the timing.
    fn warn_about_start_timing(&mut self, offset: u32) {
        let is_known = self.has_guest_timing || !self.warnings.list().is_empty();
        if TIMING.contains(&offset) && !is_known {
            self.warnings
                .add("invented the timing after a reset, for a read of", offset);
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
            _ => {
                self.warn_about_start_timing(offset);
                self.register(offset).copied()
            }
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        *self.register(offset)? = value;
        self.has_guest_timing |= TIMING.contains(&offset);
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
        self.pixel_clock.ticks_until(pixels)
    }

    fn advance(&mut self, cycles: u32) {
        if self.is_on() {
            let pixels = self.pixel_clock.cycles(cycles);
            let (horizontal, vertical) = (self.period(HORIZONTAL), self.period(VERTICAL));
            self.raster.advance(pixels, &horizontal, &vertical);
        }
    }

    fn warnings(&self) -> Vec<Warning> {
        self.warnings.list().to_vec()
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = [OLDEST_STATE, STATE_WITHOUT_WARNINGS]
            .into_iter()
            .find(|id| file.has_version(*id))
            .unwrap_or(STATE);
        let Self {
            registers,
            raster,
            pixel_clock,
            has_guest_timing,
            warnings,
        } = self;
        file.section(id, |section| {
            section.value(registers)?;
            section.value(raster)?;
            section.value(pixel_clock)?;
            if id.version < STATE.version {
                *has_guest_timing = true;
                return Ok(());
            }
            section.value(has_guest_timing)?;
            section.value(warnings)
        })?;
        if id.version == OLDEST_STATE.version {
            let vertical = self.period(VERTICAL);
            self.raster.copy_lines_again(&vertical);
        }
        Ok(())
    }
}
