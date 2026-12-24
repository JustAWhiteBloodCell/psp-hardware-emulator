//! The chip that makes the clock signals of the board. See docs/hardware/i2c.md#clock-generator.

pub struct ClockGenerator {}

impl ClockGenerator {
    /// The registers are the revision, the clock control and the spread spectrum.
    pub fn new(_registers: [u8; 3]) -> Self {
        Self {}
    }
}
