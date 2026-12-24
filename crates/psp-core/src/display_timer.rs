//! Peripheral timer 1 counts the lines of the LCD. See docs/hardware/display.md#display-timer.

use crate::{
    device::Device,
    fault::Fault,
    lcd_controller::{self, LcdController},
    memory::Memory,
    saved_state::{SectionId, StateError, StateFile},
};
use std::{cell::RefCell, rc::Rc};

const DEVICE: &str = "display timer";
const CONTROL: u32 = 0x00;
const COUNT: u32 = 0x04;
const COUNT_AT_SYNC: u32 = 0x08;
const LIMIT: u32 = 0x0C;
const STATUS: u32 = 0x20;

const STOP: u32 = 0;
/// We do not know the function of each bit.
const RUN: u32 = 0x0002_0201;

/// While the timer runs, `offset` is its count minus the lines of the LCD.
/// While it does not run, `stopped_at` is its count.
pub struct DisplayTimer {
    lcd: Rc<RefCell<LcdController>>,
    is_running: bool,
    offset: u32,
    stopped_at: u32,
}

impl DisplayTimer {
    pub fn new(lcd: Rc<RefCell<LcdController>>) -> Self {
        Self {
            lcd,
            is_running: false,
            offset: 0,
            stopped_at: 0,
        }
    }

    fn lines(&self) -> u32 {
        self.lcd.borrow().raster().lines
    }

    fn count(&self) -> u32 {
        if self.is_running {
            self.lines().wrapping_add(self.offset)
        } else {
            self.stopped_at
        }
    }

    fn set_count(&mut self, value: u32) {
        self.stopped_at = value;
        self.offset = value.wrapping_sub(self.lines());
    }

    /// The count continues at the same value after a start or a stop.
    fn set_running(&mut self, is_running: bool) {
        self.set_count(self.count());
        self.is_running = is_running;
    }

    fn count_at_sync(&self) -> u32 {
        let lines = self.lcd.borrow().raster().lines_at_sync;
        lines.wrapping_add(self.offset)
    }
}

impl Device for DisplayTimer {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            COUNT => Ok(self.count()),
            COUNT_AT_SYNC => Ok(self.count_at_sync()),
            // A write is complete immediately, so no register is busy.
            STATUS => Ok(0),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (what, only_value) = match offset {
            CONTROL if [STOP, RUN].contains(&value) => {
                self.set_running(value == RUN);
                return Ok(());
            }
            COUNT => {
                self.set_count(value);
                return Ok(());
            }
            CONTROL => ("the control value", RUN),
            LIMIT => ("the limit", u32::MAX),
            0x10 => ("the value for 0x10", 0),
            0x14 => ("the value for 0x14", 0),
            0x24 => ("the value for 0x24", 1),
            _ => return Err(unknown_register(offset)),
        };
        if value == only_value {
            return Ok(());
        }
        Err(Fault::Unsupported {
            device: DEVICE,
            what,
            value,
        })
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            // The LCD controller has its own slot.
            lcd: _,
            is_running,
            offset,
            stopped_at,
        } = self;
        file.saved_by(lcd_controller::DEVICE);
        file.section(id, |section| {
            section.value(is_running)?;
            section.value(offset)?;
            section.value(stopped_at)
        })
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}
