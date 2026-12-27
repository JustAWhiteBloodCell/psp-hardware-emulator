//! The times of the frames in a window. See docs/speed.md#your-display

use std::{fmt, time::Duration};

#[derive(Clone, Copy, Default)]
pub struct FrameTime {
    /// The time without the wait of the speed limit.
    pub work: Duration,
    /// The time with this wait.
    pub complete: Duration,
    /// The frame had no time to wait.
    pub is_late: bool,
}

/// One line of the table: the frames of one type of window.
pub struct FrameTimes {
    name: &'static str,
    frames: Vec<FrameTime>,
}

/// The table for the user.
pub struct Table(pub Vec<FrameTimes>);

impl FrameTimes {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            frames: Vec::new(),
        }
    }

    pub fn add(&mut self, frame: FrameTime) {
        self.frames.push(frame);
    }

    /// With an even number of frames, this is the longer one of the two in the middle.
    fn median(&self) -> Duration {
        let mut times: Vec<_> = self.frames.iter().map(|frame| frame.work).collect();
        times.sort_unstable();
        times.get(times.len() / 2).copied().unwrap_or_default()
    }

    fn mean(&self, time: impl Fn(&FrameTime) -> Duration) -> Duration {
        let sum: Duration = self.frames.iter().map(time).sum();
        sum.checked_div(self.frames.len() as u32)
            .unwrap_or_default()
    }

    fn late(&self) -> usize {
        self.frames.iter().filter(|frame| frame.is_late).count()
    }
}

impl fmt::Display for Table {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        let titles = ["median", "mean", "with wait", "late"];
        let [median, mean, complete, late] = titles;
        write!(
            text,
            "{:<14}{median:>10}{mean:>10}{complete:>11}{late:>13}",
            "window"
        )?;
        for times in &self.0 {
            let late = format!("{} of {}", times.late(), times.frames.len());
            write!(
                text,
                "\n{:<14}{:>10}{:>10}{:>11}{late:>13}",
                times.name,
                milliseconds(times.median()),
                milliseconds(times.mean(|frame| frame.work)),
                milliseconds(times.mean(|frame| frame.complete)),
            )?;
        }
        Ok(())
    }
}

fn milliseconds(time: Duration) -> String {
    format!("{:.2} ms", time.as_secs_f64() * 1000.0)
}
