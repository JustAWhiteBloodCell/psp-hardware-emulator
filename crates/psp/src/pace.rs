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
        self.delay_after_wait(now, Duration::ZERO)
    }

    /// The same, if the complete frame then waited until the window was ready.
    ///
    /// The host gets this frame immediately after the wait. Thus it is a part of the time that comes
    /// back. Without this, the sound gets one frame too many after each slow picture.
    pub fn delay_after_wait(&mut self, now: Duration, waited: Duration) -> Duration {
        let end = self.last + FRAME;
        let most_lost = MOST_LOST.saturating_sub(waited.min(FRAME));
        self.last = end.max(now.saturating_sub(most_lost));
        end.saturating_sub(now)
    }
}
