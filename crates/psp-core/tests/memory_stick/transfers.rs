//! The commands that move sectors. See docs/hardware/memory-stick-media.md#commands.

use crate::{
    GET_INTERRUPT, READ_REGISTERS, SELECT_REGISTERS, WRITE_REGISTERS, receive, send,
    storage::Sectors, unsupported, with_storage,
};
use psp_core::{
    fault::Fault,
    memory_stick::{MemoryStick, Sector, Storage, StorageError},
};

const READ_LONG: u32 = 2;
const SET_LONG_COMMAND: u32 = 9;
const WRITE_LONG: u32 = 13;
const SET_COMMAND: u32 = 14;

const READ_DATA: u8 = 0x20;
const WRITE_DATA: u8 = 0x21;
const STOP: u8 = 0x25;
const SLEEP: u8 = 0x11;

const REFUSED: u8 = 1 << 0;
const NEEDS_DATA: u8 = 1 << 5;
const ERROR: u8 = 1 << 6;
const COMPLETE: u8 = 1 << 7;

pub fn command(controller: &mut MemoryStick, command: u8, count: u16, address: u32) -> u8 {
    let mut data = vec![command];
    data.extend(count.to_be_bytes());
    data.extend(address.to_be_bytes());
    send(controller, SET_LONG_COMMAND, &data).unwrap();
    interrupt(controller)
}

pub fn interrupt(controller: &mut MemoryStick) -> u8 {
    receive(controller, GET_INTERRUPT, 1).unwrap()[0]
}

fn read_sector(controller: &mut MemoryStick) -> Result<Vec<u8>, Fault> {
    receive(controller, READ_LONG, 512)
}

#[test]
fn a_read_gives_each_sector_after_its_int() {
    let sectors = Sectors::new(8);
    let mut controller = with_storage(sectors.clone());
    assert_eq!(command(&mut controller, READ_DATA, 3, 5), NEEDS_DATA);
    for (number, next) in [(5, NEEDS_DATA), (6, NEEDS_DATA), (7, COMPLETE)] {
        let bytes = read_sector(&mut controller).unwrap();
        assert_eq!(bytes, sectors.sector(number), "{number}");
        assert_eq!(interrupt(&mut controller), next, "{number}");
    }
}

#[test]
fn a_write_takes_each_sector_after_its_int() {
    let sectors = Sectors::new(8);
    let mut controller = with_storage(sectors.clone());
    assert_eq!(command(&mut controller, WRITE_DATA, 2, 6), NEEDS_DATA);
    for (value, next) in [(0x11, NEEDS_DATA), (0x22, COMPLETE)] {
        send(&mut controller, WRITE_LONG, &[value; 512]).unwrap();
        assert_eq!(interrupt(&mut controller), next);
    }
    assert_eq!(sectors.sector(5), Sectors::new(8).sector(5));
    assert_eq!(sectors.sector(6), [0x11; 512]);
    assert_eq!(sectors.sector(7), [0x22; 512]);
}

/// The driver of 2.50 sends the sectors later, with no new command. Then it sends STOP.
#[test]
fn a_write_without_a_count_continues_until_stop() {
    let sectors = Sectors::new(8);
    let mut controller = with_storage(sectors.clone());
    assert_eq!(command(&mut controller, WRITE_DATA, 0, 3), NEEDS_DATA);
    for value in [0x11, 0x22] {
        send(&mut controller, WRITE_LONG, &[value; 512]).unwrap();
        assert_eq!(interrupt(&mut controller), NEEDS_DATA);
    }
    assert_eq!(command(&mut controller, STOP, 0, 0), COMPLETE);
    assert_eq!(sectors.sector(3), [0x11; 512]);
    assert_eq!(sectors.sector(4), [0x22; 512]);
    assert_eq!(sectors.sector(5), Sectors::new(8).sector(5));
    assert_eq!(command(&mut controller, READ_DATA, 1, 3), NEEDS_DATA);
}

#[test]
fn a_write_without_a_count_ends_at_the_end_of_the_stick() {
    let mut controller = with_storage(Sectors::new(8));
    assert_eq!(command(&mut controller, WRITE_DATA, 0, 7), NEEDS_DATA);
    send(&mut controller, WRITE_LONG, &[0; 512]).unwrap();
    assert_eq!(interrupt(&mut controller), COMPLETE);
    for first in [8, u32::MAX] {
        let refused = command(&mut controller, WRITE_DATA, 0, first);
        assert_eq!(refused, COMPLETE | REFUSED, "{first}");
    }
}

/// The count of the sectors up to the end does not have only 16 bits.
#[test]
fn a_write_without_a_count_can_be_long() {
    let mut controller = with_storage(Sectors::filled(0x1_0001, 0));
    assert_eq!(command(&mut controller, WRITE_DATA, 0, 0), NEEDS_DATA);
    send(&mut controller, WRITE_LONG, &[0; 512]).unwrap();
    assert_eq!(interrupt(&mut controller), NEEDS_DATA);
}

#[test]
fn a_short_command_uses_the_registers() {
    let mut controller = with_storage(Sectors::new(8));
    send(&mut controller, SELECT_REGISTERS, &[0x11, 6, 0x11, 6]).unwrap();
    send(&mut controller, WRITE_REGISTERS, &[0, 1, 0, 0, 0, 4]).unwrap();
    send(&mut controller, SET_COMMAND, &[READ_DATA]).unwrap();
    assert_eq!(read_sector(&mut controller).unwrap()[0], 4);
    assert_eq!(interrupt(&mut controller), COMPLETE);
}

#[test]
fn a_long_command_changes_the_registers() {
    let mut controller = with_storage(Sectors::new(8));
    send(&mut controller, SELECT_REGISTERS, &[0x11, 6, 0x11, 6]).unwrap();
    let data = [STOP, 1, 2, 3, 4, 5, 6];
    send(&mut controller, SET_LONG_COMMAND, &data).unwrap();
    let bytes = receive(&mut controller, READ_REGISTERS, 6).unwrap();
    assert_eq!(bytes[..6], [1, 2, 3, 4, 5, 6]);
}

#[test]
fn the_stick_refuses_sectors_after_its_end() {
    for (first, count) in [(8, 1), (7, 2), (0, 9), (u32::MAX, 1), (u32::MAX, u16::MAX)] {
        for code in [READ_DATA, WRITE_DATA] {
            let mut controller = with_storage(Sectors::new(8));
            let actual = command(&mut controller, code, count, first);
            assert_eq!(actual, COMPLETE | REFUSED, "{first} {count}");
        }
    }
}

#[test]
fn stop_ends_a_transfer() {
    let sectors = Sectors::new(8);
    for code in [READ_DATA, WRITE_DATA] {
        let mut controller = with_storage(sectors.clone());
        command(&mut controller, code, 3, 0);
        assert_eq!(command(&mut controller, STOP, 0, 0), COMPLETE);
        let fault = unsupported("a data packet without a command", READ_LONG);
        assert_eq!(read_sector(&mut controller), Err(fault));
        assert_eq!(command(&mut controller, READ_DATA, 1, 2), NEEDS_DATA);
    }
    assert_eq!(sectors.sector(0), Sectors::new(8).sector(0));
}

#[test]
fn a_sector_that_the_host_cannot_read_gives_an_error() {
    let mut sectors = Sectors::new(8);
    sectors.damaged = Some(1);
    let mut controller = with_storage(sectors);
    assert_eq!(command(&mut controller, READ_DATA, 3, 0), NEEDS_DATA);
    assert_eq!(read_sector(&mut controller).unwrap()[0], 0);
    assert_eq!(interrupt(&mut controller), COMPLETE | ERROR);
    assert_eq!(command(&mut controller, STOP, 0, 0), COMPLETE);
}

#[test]
fn a_sector_that_the_host_cannot_write_gives_an_error() {
    let mut sectors = Sectors::new(8);
    sectors.damaged = Some(1);
    let mut controller = with_storage(sectors);
    assert_eq!(command(&mut controller, WRITE_DATA, 3, 1), NEEDS_DATA);
    send(&mut controller, WRITE_LONG, &[0; 512]).unwrap();
    assert_eq!(interrupt(&mut controller), COMPLETE | ERROR);
}

fn status_0(controller: &mut MemoryStick) -> u8 {
    send(controller, SELECT_REGISTERS, &[2, 1, 0, 0]).unwrap();
    receive(controller, READ_REGISTERS, 1).unwrap()[0]
}

#[test]
fn a_protected_stick_refuses_a_write() {
    let mut sectors = Sectors::new(8);
    assert_eq!(status_0(&mut with_storage(sectors.clone())), 0);
    sectors.is_protected = true;
    let mut controller = with_storage(sectors);
    assert_eq!(status_0(&mut controller), 1);
    let refused = COMPLETE | ERROR | REFUSED;
    assert_eq!(command(&mut controller, WRITE_DATA, 1, 0), refused);
    assert_eq!(command(&mut controller, READ_DATA, 1, 0), NEEDS_DATA);
}

#[test]
fn a_stick_sleeps_until_the_next_command() {
    for code in [READ_DATA, WRITE_DATA] {
        let mut controller = with_storage(Sectors::new(8));
        assert_eq!(command(&mut controller, SLEEP, 0, 0), COMPLETE);
        assert_eq!(status_0(&mut controller), 0b10);
        assert_eq!(command(&mut controller, SLEEP, 0, 0), COMPLETE);
        assert_eq!(status_0(&mut controller), 0b10);
        assert_eq!(command(&mut controller, code, 1, 2), NEEDS_DATA);
        assert_eq!(status_0(&mut controller), 0);
    }
    let mut controller = with_storage(Sectors::new(8));
    command(&mut controller, SLEEP, 0, 0);
    assert_eq!(command(&mut controller, STOP, 0, 0), COMPLETE);
    assert_eq!(status_0(&mut controller), 0);
}

#[test]
fn a_stick_without_power_does_not_sleep_after_it() {
    let mut controller = with_storage(Sectors::new(8));
    command(&mut controller, SLEEP, 0, 0);
    controller.switch_off();
    controller.switch_on();
    assert_eq!(status_0(&mut controller), 0);
}

/// It has no function for a write, so it cannot change a file.
struct OnlyReads;

impl Storage for OnlyReads {
    fn sector_count(&self) -> u32 {
        1
    }

    fn read_sector(&mut self, _: u32, _: &mut Sector) -> Result<(), StorageError> {
        Ok(())
    }
}

#[test]
fn a_storage_is_protected_if_it_does_not_tell_differently() {
    assert!(OnlyReads.is_protected());
    assert_eq!(OnlyReads.write_sector(0, &[0; 512]), Err(StorageError));
}

#[test]
fn an_unknown_command_is_a_fault() {
    for code in [0x00, 0x12, 0x26, 0xFF] {
        let mut controller = with_storage(Sectors::new(8));
        let fault = unsupported("the command of the stick", code.into());
        let short = send(&mut controller, SET_COMMAND, &[code]);
        assert_eq!(short, Err(fault), "{code:#x}");
        let mut controller = with_storage(Sectors::new(8));
        let long = send(&mut controller, SET_LONG_COMMAND, &[code, 0, 1, 0, 0, 0, 0]);
        assert_eq!(long, Err(fault), "{code:#x}");
    }
}

#[test]
fn a_command_without_sectors_is_a_fault() {
    let mut controller = with_storage(Sectors::new(8));
    let fault = unsupported("a command with the data count", 0);
    let data = [READ_DATA, 0, 0, 0, 0, 0, 0];
    let result = send(&mut controller, SET_LONG_COMMAND, &data);
    assert_eq!(result, Err(fault));
}

#[test]
fn a_command_during_a_transfer_is_a_fault() {
    for code in [WRITE_DATA, SLEEP] {
        let mut controller = with_storage(Sectors::new(8));
        command(&mut controller, READ_DATA, 2, 0);
        let fault = unsupported("a command during the transfer", code.into());
        let data = [code, 0, 1, 0, 0, 0, 0];
        let result = send(&mut controller, SET_LONG_COMMAND, &data);
        assert_eq!(result, Err(fault));
    }
}

#[test]
fn a_data_packet_must_have_the_direction_and_size_of_the_command() {
    let mut controller = with_storage(Sectors::new(8));
    let fault = unsupported("a packet with the size", 256);
    command(&mut controller, READ_DATA, 1, 0);
    assert_eq!(receive(&mut controller, READ_LONG, 256), Err(fault));
    let wrong = send(&mut controller, WRITE_LONG, &[0; 512]);
    let fault = unsupported("a data packet without a command", WRITE_LONG);
    assert_eq!(wrong, Err(fault));
}
