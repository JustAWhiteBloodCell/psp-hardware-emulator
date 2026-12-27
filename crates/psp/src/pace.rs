use std::time::Duration;

/// 525 x 286 pixels at 9 MHz.
const FRAME: Duration = Duration::from_nanos(16_683_333);
/// The silence before the sound has the same length, so the sound device has enough words until then.
const MOST_LOST: Duration = Duration::from_millis(50);

/// Limits the speed to the frame rate of the LCD. See docs/hardware/display.md.
#[derive(Default)]
pub struct Pace {
    /// The end of the last frame. After a slow frame, it is earlier than the real end.
    last: Duration,
}

impl Pace {
    /// The time to wait after a frame. `now` is the time since the start.
    ///
    /// A slow host does not wait. The next frames are shorter, until the lost time is back. Only the
    /// last 50 ms come back, so the console is not too fast for a long time after a pause.
    pub fn delay(&mut self, now: Duration) -> Duration {
        let end = self.last + FRAME;
        self.last = end.max(now.saturating_sub(MOST_LOST));
        end.saturating_sub(now)
    }
}
