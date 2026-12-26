//! The speed of the main CPU. See docs/design.md#ticks

use super::Machine;

impl Machine {
    /// Without a known frequency, the CPU keeps its old speed. The registers have a warning.
    pub(super) fn find_speed(&mut self) {
        let pll = self.system_registers.borrow().pll_speed();
        let ratio = self.clock_ratio.borrow().cpu();
        if let (Some(pll), Some(ratio)) = (pll, ratio) {
            self.cpu_clock.set_speed(pll.times(ratio));
        }
    }
}
