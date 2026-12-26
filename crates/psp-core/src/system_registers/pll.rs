//! The frequency of the PLL. See docs/hardware/sysreg.md#clock-select

use super::{PLL_222_MHZ, PLL_FREQUENCY, Stored, SystemRegisters};
use crate::{cpu_clock::Ratio, fault::Fault};

impl SystemRegisters {
    /// The change is complete immediately. This is a guess.
    pub(super) fn change_pll(&mut self, index: u32) -> Result<(), Fault> {
        self.store(PLL_FREQUENCY, index)?;
        self.pll_speed = self.find_pll_speed();
        if self.pll_speed.is_none() {
            self.warnings
                .add("the emulator keeps the old speed for the PLL index", index);
        }
        if index != PLL_222_MHZ {
            self.warnings.add(
                "the emulator keeps 111 MHz for the bus at the PLL index",
                index,
            );
        }
        Ok(())
    }

    /// The machine needs it after each access to a device, so a write calculates it.
    pub(crate) fn pll_speed(&self) -> Option<Ratio> {
        self.pll_speed
    }

    /// See docs/hardware/sysreg.md#pll-multiplier
    pub(super) fn find_pll_speed(&self) -> Option<Ratio> {
        let register = |stored: &&Stored| stored.offset == PLL_FREQUENCY;
        let index = self.stored.iter().find(register)?.value;
        let ratio = match index {
            0 => Ratio::new(1, 6),
            1 => Ratio::new(2, 3),
            2 => Ratio::new(6, 7),
            PLL_222_MHZ => Ratio::ONE,
            4 => Ratio::new(6, 5),
            5 => Ratio::new(3, 2),
            8 => Ratio::new(1, 12),
            9 => Ratio::new(1, 3),
            10 => Ratio::new(3, 7),
            11 => Ratio::new(1, 2),
            12 => Ratio::new(3, 5),
            13 => Ratio::new(3, 4),
            _ => return None,
        };
        Some(ratio)
    }
}
