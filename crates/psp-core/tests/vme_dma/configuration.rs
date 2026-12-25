//! The memory of the configuration. See docs/hardware/vme.md#configurations

use super::{
    COMMAND, Chip, LOCAL_ADDRESS,
    run::{BACK, OUTPUT, elements, field},
};
use psp_core::{fault::Fault, saved_state::StateFile};

const LOAD: u32 = 0x05;
const CONFIGURATION: u32 = 0x040F_8000;
const LAST: u32 = 0x1A0;
const RAM: u32 = 0x0800_1000;

impl Chip {
    fn with_loaded_configuration() -> Self {
        let mut chip = Self::new();
        for offset in (0..=LAST + 4).step_by(4) {
            chip.store(RAM + offset, 0x100 + offset).unwrap();
        }
        chip.run(&[(LOCAL_ADDRESS, 0x4000_0000 | RAM), (COMMAND, LOAD)])
            .unwrap();
        chip
    }
}

#[test]
fn a_load_gives_the_configuration_its_words() {
    let mut chip = Chip::with_loaded_configuration();
    for offset in (0..=LAST).step_by(4) {
        assert_eq!(chip.read(CONFIGURATION + offset), 0x100 + offset);
    }
    let absent = Fault::Unmapped(psp_core::address::PhysAddr(CONFIGURATION + LAST + 4));
    assert_eq!(chip.store(CONFIGURATION + LAST + 4, 0), Err(absent));
    assert!(chip.is_line_active());
    assert_eq!(chip.engine.warnings(), []);
}

#[test]
fn the_program_can_change_a_word() {
    let mut chip = Chip::with_loaded_configuration();
    chip.store(CONFIGURATION + 0xC4, 7).unwrap();
    let words = [0xC0, 0xC4, 0xC8].map(|offset| chip.read(CONFIGURATION + offset));
    assert_eq!(words, [0x1C0, 7, 0x1C8]);
}

#[test]
fn a_saved_state_has_the_configuration() {
    let mut chip = Chip::with_loaded_configuration();
    chip.select_other();
    let bytes = chip.save();
    let mut chip = Chip::new();
    let mut file = StateFile::load(&bytes).unwrap();
    chip.bus.state(&mut file).unwrap();
    file.scope("Media Engine", |file| chip.engine.saved_state(file))
        .unwrap();
    assert_eq!(chip.read(CONFIGURATION + LAST), 0);
    chip.select_other();
    assert_eq!(chip.read(CONFIGURATION + LAST), 0x100 + LAST);
}

const COPY: u32 = 0x03;

#[test]
fn a_command_selects_the_other_configuration() {
    let mut chip = Chip::with_loaded_configuration();
    chip.select_other();
    assert!(chip.is_line_active());
    assert_eq!(chip.read(CONFIGURATION), 0);
    chip.store(CONFIGURATION, 5).unwrap();
    chip.select_other();
    assert_eq!(chip.read(CONFIGURATION), 0x100);
    chip.select_other();
    assert_eq!(chip.read(CONFIGURATION), 5);
    assert_eq!(chip.engine.warnings(), []);
}

#[test]
fn a_command_copies_the_other_configuration() {
    let mut chip = Chip::with_loaded_configuration();
    chip.select_other();
    chip.run(&[(COMMAND, COPY)]).unwrap();
    chip.store(CONFIGURATION, 5).unwrap();
    let words = [0, 4, LAST].map(|offset| chip.read(CONFIGURATION + offset));
    assert_eq!(words, [5, 0x104, 0x100 + LAST]);
    chip.select_other();
    assert_eq!(chip.read(CONFIGURATION), 0x100);
}

/// The program prepares the next run while the VME works.
#[test]
fn a_run_selects_the_other_configuration() {
    let mut chip = Chip::new();
    chip.configure(&elements(0x8000));
    chip.set(BACK, 0x8000_0000);
    chip.set(OUTPUT, 0x8006_0040);
    chip.run_configuration().unwrap();
    assert_eq!(chip.read(CONFIGURATION), 0);
    chip.select_other();
    assert_eq!(chip.read(CONFIGURATION), 0x0200_8000);
}

#[test]
fn a_run_without_a_configuration_is_a_fault() {
    let mut chip = Chip::new();
    assert_eq!(chip.run_configuration(), field("a bit", 0x80, 0));
}
