//! The option and the menu can both move the stick.

#[path = "program/temporary.rs"]
mod temporary;

use console_files::stick_image::StickImage;
use psp::{
    menu::Place,
    slot::{Removals, Slot},
};
use psp_core::{
    access::Access,
    address::PhysAddr,
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
};
use std::fs;
use temporary::Temporary;

fn machine() -> Machine {
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    Machine::new([0; 0x1000], nand, keys, GraphicsEngine::default())
}

/// See docs/hardware/sysreg.md#memory-stick-connection
fn has_stick(machine: &mut Machine) -> bool {
    machine.bus.read32(PhysAddr(0x1C10_0080)).unwrap() & 0x100 != 0
}

/// The option keeps the stick outside from the frame 3 to the frame 5.
fn slot(name: &str) -> Slot<StickImage> {
    let file = Temporary::new(name);
    fs::write(file.path(), vec![1; 32 * 512]).unwrap();
    let image = StickImage::open(file.text()).unwrap();
    let mut removals = Removals::default();
    removals.add("3", "5").unwrap();
    Slot::new(Some(image), removals)
}

/// Gives the place of the stick in the frames 1 to 7.
fn places(name: &str, frames_of_the_user: &[u64]) -> String {
    let mut machine = machine();
    let mut slot = slot(name);
    let place = |frame| {
        // The user reacts to the frame before.
        if frames_of_the_user.contains(&frame) {
            slot.change(&mut machine);
        }
        slot.start_frame(&mut machine, frame);
        let is_inside = has_stick(&mut machine);
        assert_eq!(slot.place() == Some(Place::Inside), is_inside, "{frame}");
        if is_inside { 'I' } else { '-' }
    };
    (1..8).map(place).collect()
}

#[test]
fn the_option_moves_the_stick_without_the_user() {
    assert_eq!(places("slot-option", &[]), "II---II");
}

#[test]
fn the_last_change_of_the_option_or_the_user_wins() {
    for (frames, expected) in [
        (&[4][..], "II-IIII"),
        (&[2], "I----II"),
        (&[4, 5], "II-I-II"),
        (&[7], "II---I-"),
    ] {
        assert_eq!(places("slot-user", frames), expected, "{frames:?}");
    }
}

/// The user saw the stick inside and removes it. The option removes it in the same frame.
#[test]
fn the_user_and_the_option_can_do_the_same_change_in_one_frame() {
    assert_eq!(places("slot-same", &[3]), "II---II");
}

#[test]
fn a_slot_without_an_image_stays_empty() {
    let mut machine = machine();
    let mut slot = Slot::<StickImage>::new(None, Removals::default());
    slot.start_frame(&mut machine, 1);
    slot.change(&mut machine);
    assert_eq!(slot.place(), None);
    assert!(!has_stick(&mut machine));
}

/// The new machine has no stick. The option keeps the stick outside in the frames 3 to 5.
#[test]
fn a_load_puts_the_stick_in_its_place_at_the_save() {
    for (frame, place, expected) in [
        (1, Place::Inside, "II---II"),
        (1, Place::Outside, "-----II"),
        (3, Place::Inside, "---II"),
        (4, Place::Inside, "III"),
        (4, Place::Outside, "--I"),
    ] {
        let mut slot = slot("slot-load");
        slot.start_frame(&mut machine(), 1);
        let mut machine = machine();
        slot.fill(&mut machine, place);
        slot.go_to(place, frame - 1);
        assert_eq!(slot.place(), Some(place));
        let places: String = (frame..frame + expected.len() as u64)
            .map(|frame| {
                slot.start_frame(&mut machine, frame);
                if has_stick(&mut machine) { 'I' } else { '-' }
            })
            .collect();
        assert_eq!(places, expected, "{frame} {place:?}");
    }
}
