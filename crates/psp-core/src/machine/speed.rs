//! The speed of the two CPUs. See docs/design.md#ticks

use super::Machine;

impl Machine {
    /// Without a known frequency, the CPU keeps its old speed. The registers have a warning.
    pub(super) fn find_speed(&mut self) {
        let pll = self.system_registers.borrow().pll_speed();
        let Some(pll) = pll else { return };
        self.media_engine.set_pll(pll);
        if let Some(ratio) = self.clock_ratio.borrow().cpu() {
            self.cpu_clock.set_speed(pll.times(ratio));
        }
    }
}
