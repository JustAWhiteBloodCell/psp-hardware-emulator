//! The memory of the configuration. See docs/hardware/vme.md#configurations

use super::{COMMAND, Chip, LOCAL_ADDRESS, unsupported};
use psp_core::{fault::Fault, saved_state::StateFile, warning::Warning};

const LOAD: u32 = 0x05;
const RUN: u32 = 0x18;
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
    let bytes = Chip::with_loaded_configuration().save();
    let mut chip = Chip::new();
    let mut file = StateFile::load(&bytes).unwrap();
    chip.bus.state(&mut file).unwrap();
    file.scope("Media Engine", |file| chip.engine.saved_state(file))
        .unwrap();
    assert_eq!(chip.read(CONFIGURATION + LAST), 0x100 + LAST);
}

#[test]
fn a_run_is_a_fault() {
    let mut chip = Chip::with_loaded_configuration();
    let fault = unsupported("the command", RUN);
    assert_eq!(chip.run(&[(COMMAND, RUN)]), fault);
}

/// We do not know their function, so each one gives a warning.
#[test]
fn two_commands_do_nothing() {
    let mut chip = Chip::with_loaded_configuration();
    for command in [0x03, 0x08, 0x08] {
        chip.run(&[(COMMAND, command)]).unwrap();
        assert!(chip.is_line_active());
    }
    let warning = |value, count| Warning {
        device: super::DEVICE,
        what: "did nothing for command".into(),
        value,
        count,
    };
    assert_eq!(chip.engine.warnings(), [warning(3, 1), warning(8, 2)]);
    assert_eq!(chip.read(CONFIGURATION), 0x100);
}
