//! Tells the user about a power-off. See docs/design.md#power-off

use psp_core::syscon::Power;

#[derive(Default)]
pub struct PowerNotice {
    is_off: bool,
}

impl PowerNotice {
    /// Use this before and after each change of the buttons, because a press can start the console
    /// for less than one frame.
    pub fn examine(&mut self, power: Power) {
        let is_off = power == Power::Off;
        if is_off && !self.is_off {
            println!("the console is off");
        }
        self.is_off = is_off;
    }
}
