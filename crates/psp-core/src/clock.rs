//! The clock of the kernel. See docs/hardware/timers.md#kernel-clock.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    rate::Rate,
    saved_state::{SectionId, StateError, StateFile},
};

const DEVICE: &str = "clock";
const COUNT: u32 = 0x00;
const ALARM: u32 = 0x04;
const DIVISOR: u32 = 0x08;
const MULTIPLIER: u32 = 0x0C;
const UNKNOWN: u32 = 0x10;

const INTERRUPT: u64 = 1 << 19;

#[derive(Default)]
pub struct Clock {
    count: u32,
    alarm: u32,
    rate: Rate,
    is_alarm_active: bool,
}

impl Clock {
    /// The microseconds until the alarm.
    fn until_alarm(&self) -> u64 {
        u64::from(self.alarm.wrapping_sub(self.count).wrapping_sub(1)) + 1
    }
}

impl Device for Clock {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        match offset {
            COUNT => Ok(self.count),
            ALARM => Ok(self.alarm),
            DIVISOR => Ok(self.rate.divisor),
            MULTIPLIER => Ok(self.rate.multiplier),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        match offset {
            COUNT => self.count = value,
            ALARM => {
                self.alarm = value;
                self.is_alarm_active = false;
            }
            DIVISOR if value == 0 => return Err(unsupported("divisor", value)),
            DIVISOR => self.rate = Rate::new(self.rate.multiplier, value),
            MULTIPLIER => self.rate = Rate::new(value, self.rate.divisor),
            UNKNOWN if value == 0 => {}
            UNKNOWN => return Err(unsupported("value for 0x10", value)),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        if self.is_alarm_active { INTERRUPT } else { 0 }
    }

    fn cycles_to_event(&self) -> Option<u64> {
        if self.is_alarm_active {
            return None;
        }
        self.rate.cpu_cycles_until(self.until_alarm())
    }

    fn advance(&mut self, cycles: u32) {
        let microseconds = self.rate.cycles(cycles);
        self.is_alarm_active |= microseconds >= self.until_alarm();
        self.count = self.count.wrapping_add(microseconds as u32);
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self {
            count,
            alarm,
            rate,
            is_alarm_active,
        } = self;
        file.section(id, |section| {
            section.value(count)?;
            section.value(alarm)?;
            section.value(rate)?;
            section.value(is_alarm_active)
        })
    }
}

fn unsupported(what: &'static str, value: u32) -> Fault {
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
