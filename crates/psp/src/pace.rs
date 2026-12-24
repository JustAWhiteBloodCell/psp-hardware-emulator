use std::time::Duration;

/// 525 x 286 pixels at 9 MHz.
const FRAME: Duration = Duration::from_nanos(16_683_333);

/// Limits the speed to the frame rate of the LCD. See docs/hardware/display.md.
#[derive(Default)]
pub struct Pace {
    /// The end of the last frame.
    last: Duration,
}

impl Pace {
    /// The time to wait after a frame. `now` is the time since the start.
    ///
    /// A slow host does not wait, and the lost time does not make later frames faster.
    pub fn delay(&mut self, now: Duration) -> Duration {
        let end = self.last + FRAME;
        self.last = end.max(now);
        end.saturating_sub(now)
    }
}
