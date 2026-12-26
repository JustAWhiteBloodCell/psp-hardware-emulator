//! Inserts and removes a medium of the user during a run. See docs/menu-bar.md#rules

use crate::{iso_file::IsoFile, menu::Place, presses::frames};
use console_files::stick_image::StickImage;
use psp_core::{machine::Machine, memory_stick::Stick};
use std::ops::RangeInclusive;

/// The frames in which the medium is not in the console.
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

/// An image that a machine can get more than one time.
pub trait Medium {
    fn insert(&self, machine: &mut Machine);
    fn remove(&self, machine: &mut Machine);
}

/// The changes of the stick stay in the image, also while the stick is outside.
impl Medium for StickImage {
    fn insert(&self, machine: &mut Machine) {
        machine.insert_memory_stick(Stick::new(Box::new(self.clone())));
    }

    fn remove(&self, machine: &mut Machine) {
        machine.remove_memory_stick();
    }
}

impl Medium for IsoFile {
    fn insert(&self, machine: &mut Machine) {
        machine.insert_disc(Box::new(self.clone()));
    }

    fn remove(&self, machine: &mut Machine) {
        machine.remove_disc();
    }
}

/// Without an image, the slot is always empty.
pub struct Slot<M> {
    image: Option<M>,
    removals: Removals,
    /// The place that the option gave in the last frame. The user can move the medium after that.
    place_of_option: Place,
    place: Place,
}

impl<M: Medium> Slot<M> {
    pub fn new(image: Option<M>, removals: Removals) -> Self {
        Self {
            image,
            removals,
            place_of_option: Place::Outside,
            place: Place::Outside,
        }
    }

    pub fn image(&self) -> Option<&M> {
        self.image.as_ref()
    }

    /// The place of the medium, or `None` without an image.
    pub fn place(&self) -> Option<Place> {
        self.image.is_some().then_some(self.place)
    }

    /// Removes or inserts the medium for the user.
    pub fn change(&mut self, machine: &mut Machine) {
        let place = match self.place {
            Place::Inside => Place::Outside,
            Place::Outside => Place::Inside,
        };
        self.put(machine, place);
    }

    /// The option moves the medium only if the frame before had a different place in the option.
    /// Thus the last change wins.
    pub fn start_frame(&mut self, machine: &mut Machine, frame: u64) {
        let place = self.place_of_option_in(frame);
        if place != self.place_of_option {
            self.place_of_option = place;
            self.put(machine, place);
        }
    }

    /// Prepares a new machine for the load of a state. The slot continues with the old one.
    pub fn fill(&self, machine: &mut Machine, place: Place) {
        if let (Some(image), Place::Inside) = (&self.image, place) {
            image.insert(machine);
        }
    }

    /// Continues with a machine from `fill`, which did this frame before the save.
    pub fn go_to(&mut self, place: Place, last_frame: u64) {
        self.place = place;
        self.place_of_option = self.place_of_option_in(last_frame);
    }

    fn place_of_option_in(&self, frame: u64) -> Place {
        if self.removals.contain(frame) {
            Place::Outside
        } else {
            Place::Inside
        }
    }

    fn put(&mut self, machine: &mut Machine, place: Place) {
        let Some(image) = &self.image else {
            return;
        };
        if place == self.place {
            return;
        }
        match place {
            Place::Inside => image.insert(machine),
            Place::Outside => image.remove(machine),
        }
        self.place = place;
    }
}

/// The media that the user can move during a run.
pub struct Slots {
    pub stick: Slot<StickImage>,
    pub disc: Slot<IsoFile>,
}

impl Slots {
    pub fn start_frame(&mut self, machine: &mut Machine, frame: u64) {
        self.stick.start_frame(machine, frame);
        self.disc.start_frame(machine, frame);
    }

    pub fn show_reads(&self) {
        if let Some(disc) = self.disc.image() {
            println!("disc: the guest read {}", disc.reads());
        }
        if let Some(stick) = self.stick.image() {
            println!("Memory Stick: the guest read {}", stick.reads());
        }
    }
}
