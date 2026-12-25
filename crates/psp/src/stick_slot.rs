//! Inserts and removes the Memory Stick in frames that the user gives.
//! See docs/formats/stick-image.md#use

use crate::{menu::Place, presses::frames, stick_image::StickImage};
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
    /// The place that the option gave in the last frame. The user can move the stick after that.
    place_of_option: Place,
    place: Place,
}

impl StickSlot {
    pub fn new(image: Option<StickImage>, removals: Removals) -> Self {
        Self {
            image,
            removals,
            place_of_option: Place::Outside,
            place: Place::Outside,
        }
    }

    /// The place of the stick, or `None` without an image.
    pub fn place(&self) -> Option<Place> {
        self.image.is_some().then_some(self.place)
    }

    /// Removes or inserts the stick for the user.
    pub fn change(&mut self, machine: &mut Machine) {
        let place = match self.place {
            Place::Inside => Place::Outside,
            Place::Outside => Place::Inside,
        };
        self.put(machine, place);
    }

    /// The option moves the stick only if the frame before had a different place in the option.
    /// Thus the last change wins.
    pub fn start_frame(&mut self, machine: &mut Machine, frame: u64) {
        let place = if self.removals.contain(frame) {
            Place::Outside
        } else {
            Place::Inside
        };
        if place != self.place_of_option {
            self.place_of_option = place;
            self.put(machine, place);
        }
    }

    /// The changes of the stick stay in the image, also while the stick is outside.
    fn put(&mut self, machine: &mut Machine, place: Place) {
        let Some(image) = &self.image else {
            return;
        };
        if place == self.place {
            return;
        }
        match place {
            Place::Inside => {
                machine.insert_memory_stick(Stick::new(Box::new(image.clone())));
            }
            Place::Outside => machine.remove_memory_stick(),
        }
        self.place = place;
    }
}
