//! The four system timers. See docs/hardware/timers.md#system-timers.

use crate::{
    device::Device,
    fault::Fault,
    memory::Memory,
    rate::Rate,
    saved_state::{Section, SectionId, StateError, StateFile, Value},
};

const DEVICE: &str = "system timers";
const TIMER_SIZE: u32 = 0x10;
const CONTROL: u32 = 0x00;
const REMAINING: u32 = 0x04;
const MULTIPLIER: u32 = 0x08;
const DIVISOR: u32 = 0x0C;
/// The first control register that a program can read with no effect on the timer.
const CONTROL_COPY: u32 = 0x100;

const LIMIT: u32 = 0x003F_FFFF;
const INTERRUPT_ENABLE: u32 = 1 << 22;
const COUNT_ENABLE: u32 = 1 << 23;
const EXPIRATIONS_SHIFT: u32 = 24;
const RESET: u32 = 1 << 31;

const FIRST_INTERRUPT: usize = 15;

struct Timer {
    limit: u32,
    remaining: u32,
    /// The enable bits of the control register.
    enabled: u32,
    /// How many times the timer expired after the last read.
    expirations: u8,
    rate: Rate,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            limit: 0,
            remaining: 0,
            enabled: 0,
            expirations: 0,
            rate: Rate::new(1, 1),
        }
    }
}

impl Timer {
    fn control(&self) -> u32 {
        self.limit | self.enabled | u32::from(self.expirations) << EXPIRATIONS_SHIFT
    }

    fn set_control(&mut self, value: u32) {
        self.limit = value & LIMIT;
        self.enabled = value & (INTERRUPT_ENABLE | COUNT_ENABLE);
        if value & RESET != 0 {
            self.remaining = self.limit;
            self.expirations = 0;
        }
    }

    fn is_interrupt_active(&self) -> bool {
        self.expirations != 0 && self.enabled & INTERRUPT_ENABLE != 0
    }

    fn cycles_to_event(&self) -> Option<u64> {
        let is_running = self.enabled & COUNT_ENABLE != 0;
        if !is_running || self.expirations != 0 {
            return None;
        }
        self.rate.cpu_cycles_until(u64::from(self.remaining) + 1)
    }

    fn advance(&mut self, cpu_cycles: u32) {
        if self.enabled & COUNT_ENABLE == 0 {
            return;
        }
        let cycles = self.rate.cycles(cpu_cycles);
        let Some(after_expiration) = cycles.checked_sub(u64::from(self.remaining) + 1) else {
            self.remaining -= cycles as u32;
            return;
        };
        let period = u64::from(self.limit) + 1;
        let expirations = 1 + after_expiration / period;
        self.remaining = self.limit - (after_expiration % period) as u32;
        self.expirations = self
            .expirations
            .saturating_add(u8::try_from(expirations).unwrap_or(u8::MAX));
    }
}

#[derive(Default)]
pub struct SystemTimers([Timer; 4]);

impl SystemTimers {
    fn timer(&mut self, offset: u32) -> Result<(&mut Timer, u32), Fault> {
        let timer = self.0.get_mut((offset / TIMER_SIZE) as usize);
        Ok((timer.ok_or(unknown_register(offset))?, offset % TIMER_SIZE))
    }
}

impl Device for SystemTimers {
    fn read(&mut self, offset: u32) -> Result<u32, Fault> {
        if let Some(copy) = offset.checked_sub(CONTROL_COPY) {
            return match self.timer(copy) {
                Ok((timer, CONTROL)) => Ok(timer.control()),
                _ => Err(unknown_register(offset)),
            };
        }
        let (timer, register) = self.timer(offset)?;
        match register {
            CONTROL => {
                let control = timer.control();
                timer.expirations = 0;
                Ok(control)
            }
            REMAINING => Ok(timer.remaining),
            MULTIPLIER => Ok(timer.rate.multiplier),
            DIVISOR => Ok(timer.rate.divisor),
            _ => Err(unknown_register(offset)),
        }
    }

    fn write(&mut self, offset: u32, value: u32, _: &mut Memory) -> Result<(), Fault> {
        let (timer, register) = self.timer(offset)?;
        match register {
            CONTROL => timer.set_control(value),
            MULTIPLIER => timer.rate = Rate::new(value, timer.rate.divisor),
            DIVISOR if value == 0 => {
                return Err(Fault::Unsupported {
                    device: DEVICE,
                    what: "divisor",
                    value,
                });
            }
            DIVISOR => timer.rate = Rate::new(timer.rate.multiplier, value),
            _ => return Err(unknown_register(offset)),
        }
        Ok(())
    }

    fn interrupts(&self) -> u64 {
        self.0
            .iter()
            .enumerate()
            .filter(|(_, timer)| timer.is_interrupt_active())
            .fold(0, |lines, (number, _)| {
                lines | 1 << (FIRST_INTERRUPT + number)
            })
    }

    fn cycles_to_event(&self) -> Option<u64> {
        self.0.iter().filter_map(Timer::cycles_to_event).min()
    }

    fn advance(&mut self, cycles: u32) {
        for timer in &mut self.0 {
            timer.advance(cycles);
        }
    }

    fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let id = SectionId {
            name: DEVICE,
            version: 1,
        };
        let Self(timers) = self;
        file.section(id, |section| section.value(timers))
    }
}

fn unknown_register(offset: u32) -> Fault {
    Fault::Register {
        device: DEVICE,
        offset,
    }
}

impl Value for Timer {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            limit,
            remaining,
            enabled,
            expirations,
            rate,
        } = self;
        section.value(limit)?;
        section.value(remaining)?;
        section.value(enabled)?;
        let has_bits = *enabled & !(INTERRUPT_ENABLE | COUNT_ENABLE) == 0;
        section.check(*limit <= LIMIT && has_bits, "the control register")?;
        section.value(expirations)?;
        section.value(rate)
    }
}
