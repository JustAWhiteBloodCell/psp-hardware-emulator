//! The clock of the Media Engine. See docs/hardware/media-engine.md#clock

use super::MediaEngine;
use crate::{
    cpu_clock::{CpuClock, Ratio},
    saved_state::{SectionId, StateError, StateFile},
    warning::Warnings,
};

const STATE: SectionId = SectionId {
    name: "clock ratio",
    version: 1,
};

pub(super) struct Speed {
    pub clock: CpuClock,
    /// The frequency of the PLL as a part of 222 MHz.
    pll: Ratio,
    /// The present value of the private register.
    register: u32,
    pub warnings: Warnings,
}

impl Default for Speed {
    fn default() -> Self {
        Self {
            clock: CpuClock::default(),
            pll: Ratio::ONE,
            register: 0,
            warnings: Warnings::new("Media Engine"),
        }
    }
}

impl Speed {
    pub fn set_register(&mut self, value: u32) {
        if value != self.register {
            self.register = value;
            if ratio(value).is_none() {
                self.warnings
                    .add("the emulator keeps the old speed for the ratio", value);
            }
            self.find();
        }
    }

    fn find(&mut self) {
        if let Some(ratio) = ratio(self.register) {
            self.clock.set_speed(self.pll.times(ratio));
        }
    }

    pub fn state(&mut self, file: &mut StateFile<'_>) -> Result<(), StateError> {
        let Self {
            clock,
            pll,
            register,
            warnings,
        } = self;
        clock.state(file)?;
        file.section(STATE, |section| {
            pll.state(section)?;
            section.value(register)?;
            section.value(warnings)
        })
    }
}

/// The register reads 0 before the first write. The program writes this value back after a wait.
fn ratio(register: u32) -> Option<Ratio> {
    if register == 0 {
        Some(Ratio::ONE)
    } else {
        Ratio::of_register(register)
    }
}

impl MediaEngine {
    /// The two CPUs get their clocks from one PLL.
    pub(crate) fn set_pll(&mut self, pll: Ratio) {
        if pll != self.speed.pll {
            self.speed.pll = pll;
            self.speed.find();
            self.end_quiet();
        }
    }
}
