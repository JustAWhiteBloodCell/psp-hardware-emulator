//! Inserts and removes the Memory Stick in frames that the user gives.
//! See docs/formats/stick-image.md#use

use crate::{presses::frames, stick_image::StickImage};
use psp_core::{machine::Machine, memory_stick::Stick};
use std::ops::RangeInclusive;

/// The frames in which the stick is not in the console.
#[derive(Clone, Default)]
pub struct Removals(Vec<RangeInclusive<u64>>);

impl Removals {
    pub fn add(&mut self, first: &str, last: &str) -> Result<(), String> {
        self.0.push(frames(first, last)?);
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn contain(&self, frame: u64) -> bool {
        self.0.iter().any(|frames| frames.contains(&frame))
    }
}

/// Without an image, the slot is always empty.
pub struct StickSlot {
    image: Option<StickImage>,
    removals: Removals,
    is_full: bool,
}

impl StickSlot {
    pub fn new(image: Option<StickImage>, removals: Removals) -> Self {
        Self {
            image,
            removals,
            is_full: false,
        }
    }

    /// The changes of the stick stay in the image, also while the stick is outside.
    pub fn start_frame(&mut self, machine: &mut Machine, frame: u64) {
        let Some(image) = &self.image else {
            return;
        };
        let is_full = !self.removals.contain(frame);
        if is_full && !self.is_full {
            machine.insert_memory_stick(Stick::new(Box::new(image.clone())));
        } else if !is_full && self.is_full {
            machine.remove_memory_stick();
        }
        self.is_full = is_full;
    }
}
