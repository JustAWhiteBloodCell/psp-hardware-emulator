//! Moves the analog stick in frames that the user gives on the command line.

use crate::presses::frames;
use psp_core::buttons::Stick;
use std::ops::RangeInclusive;

type Result<T> = std::result::Result<T, String>;

/// Each position with its frames. The first frame of a run has the number 1.
#[derive(Default)]
pub struct StickMoves(Vec<(Stick, RangeInclusive<u64>)>);

impl StickMoves {
    /// The values are X, Y, FIRST and LAST.
    pub fn add(&mut self, [x, y, first, last]: [&str; 4]) -> Result<()> {
        let stick = Stick {
            x: position("X", x)?,
            y: position("Y", y)?,
        };
        self.0.push((stick, frames(first, last)?));
        Ok(())
    }

    /// The position in this frame. Without a move, it is the position from the window.
    pub fn choose(&self, frame: u64, window: Stick) -> Stick {
        let mut moves = self.0.iter().rev();
        let found = moves.find(|(_, frames)| frames.contains(&frame));
        found.map_or(window, |&(stick, _)| stick)
    }
}

fn position(name: &str, text: &str) -> Result<u8> {
    text.parse()
        .map_err(|error| format!("{name} is {text}, but it must be from 0 to 255: {error}"))
}
