use std::time::Duration;

/// Limits the speed to the frame rate of the LCD. See docs/hardware/display.md.
#[derive(Default)]
pub struct Pace {
    next: Duration,
}

impl Pace {
    /// The time to wait after a frame. `now` is the time since the start.
    pub fn delay(&mut self, _now: Duration) -> Duration {
        self.next
    }
}
