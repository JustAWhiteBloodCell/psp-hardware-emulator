//! The power of the stick. See docs/hardware/memory-stick.md#connection.

use crate::{
    CONTROL, FIFO, GET_INTERRUPT, MOVES_DATA, NO_ANSWER, PACKET, READY, SERIAL, STATUS, read,
    receive, select_parallel,
    storage::Sectors,
    transfers::{command, interrupt},
    unsupported, with_stick, with_storage, write,
};
use psp_core::{
    device::Device,
    memory_stick::{MemoryStick, Stick},
};

const READ_LONG: u32 = 2;
const READ_DATA: u8 = 0x20;
const NEEDS_PACKET: u8 = 1 << 5;
const COMPLETE: u8 = 1 << 7;
/// The INT register is not 0.
const HAS_INT: u32 = 1 << 13;

fn status_after_packet(controller: &mut MemoryStick) -> u32 {
    write(controller, CONTROL, SERIAL).unwrap().unwrap();
    let packet = GET_INTERRUPT << 12 | 1;
    write(controller, PACKET, packet).unwrap().unwrap();
    read(controller, STATUS).unwrap().unwrap()
}

#[test]
fn a_stick_answers_only_with_power() {
    let mut controller = MemoryStick::default();
    controller.insert(Stick::new(Box::new(Sectors::new(8))));
    assert_eq!(status_after_packet(&mut controller), READY | NO_ANSWER);
    controller.switch_on();
    let expected = MOVES_DATA | HAS_INT;
    assert_eq!(status_after_packet(&mut controller), expected);
}

#[test]
fn a_controller_without_a_stick_can_have_power() {
    let mut controller = MemoryStick::default();
    controller.switch_on();
    assert_eq!(status_after_packet(&mut controller), READY | NO_ANSWER);
    controller.insert(Stick::new(Box::new(Sectors::new(8))));
    let expected = MOVES_DATA | HAS_INT;
    assert_eq!(status_after_packet(&mut controller), expected);
}

/// The driver stops the power before a restart, and it then uses serial mode again.
#[test]
fn a_stick_loses_its_mode_with_its_power() {
    let mut controller = with_stick();
    select_parallel(&mut controller);
    controller.switch_off();
    controller.switch_on();
    let expected = MOVES_DATA | HAS_INT;
    assert_eq!(status_after_packet(&mut controller), expected);
    let word = controller.read(FIFO).unwrap();
    assert_eq!(word, COMPLETE.into());
}

#[test]
fn a_stick_loses_its_command_with_its_power() {
    let mut controller = with_storage(Sectors::new(8));
    assert_eq!(command(&mut controller, READ_DATA, 2, 0), NEEDS_PACKET);
    controller.switch_off();
    controller.switch_on();
    assert_eq!(interrupt(&mut controller), COMPLETE);
    let fault = unsupported("a data packet without a command", READ_LONG);
    assert_eq!(receive(&mut controller, READ_LONG, 512), Err(fault));
}

#[test]
fn a_second_start_of_the_power_has_no_effect() {
    let mut controller = with_storage(Sectors::new(8));
    assert_eq!(command(&mut controller, READ_DATA, 2, 0), NEEDS_PACKET);
    controller.switch_on();
    assert_eq!(interrupt(&mut controller), NEEDS_PACKET);
}

#[test]
fn a_removed_stick_does_not_answer() {
    let mut controller = with_stick();
    assert!(controller.has_stick());
    controller.remove();
    assert!(!controller.has_stick());
    assert_eq!(status_after_packet(&mut controller), READY | NO_ANSWER);
}
