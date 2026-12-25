//! See docs/hardware/video-decoder.md#input-data

use crate::stream::{DATA, Unit, part, unit_address};
use psp_core::{access::Access, address::PhysAddr, bus::Bus, fault::Fault, memory::Memory};

fn unsupported(what: &'static str, value: u32) -> Fault {
    Fault::Unsupported {
        device: "video unit",
        what,
        value,
    }
}

#[test]
fn the_unit_accepts_an_address_at_the_start() {
    assert_eq!(Unit::new().read(0x200), 1);
}

/// Each bit of the address has its own place in the register.
#[test]
fn the_data_can_be_at_each_address_of_the_window() {
    for bit in 4..22 {
        let at = 0x0800_0000 | 1 << bit;
        let mut unit = Unit::with_stream(at, &part(0x67, &[0x12]));
        assert_eq!(unit.next_part(), Some(0x67), "bit {bit}");
    }
}

#[test]
fn the_window_can_be_at_a_different_address() {
    let at = 0x09C0_0040;
    let mut unit = Unit::with_stream(DATA, &[]);
    for (address, byte) in (at..).zip(part(0x68, &[1])) {
        unit.bus.write8(PhysAddr(address), byte).unwrap();
    }
    unit.write(0x111, at >> 22 << 16);
    unit.write(0x200, unit_address(at));
    unit.write(0x201, 8);
    unit.write(0x202, 1);
    unit.write(0x203, 0);
    assert_eq!(unit.next_part(), Some(0x68));
}

#[test]
fn the_data_can_be_in_the_local_ram() {
    let mut unit = Unit::new();
    unit.bus = Bus::new(Memory::local_ram());
    unit.start(0x8_0240, &part(0x65, &[1]));
    assert_eq!(unit.next_part(), Some(0x65));
}

#[test]
fn the_number_of_blocks_is_the_limit() {
    let mut stream = vec![0xFF; 128];
    stream.extend(part(0x67, &[1]));
    let mut unit = Unit::with_stream(DATA, &stream);
    unit.write(0x201, 8);
    unit.write(0x203, 0);
    assert_eq!(unit.next_part(), None);
}

#[test]
fn an_address_without_memory_is_a_fault() {
    let mut unit = Unit::with_stream(DATA, &[]);
    unit.write(0x111, 0x0500_0000 >> 22 << 16);
    unit.write(0x203, 0);
    let fault = unit.try_write(0x350, 0).unwrap_err();
    assert_eq!(fault, Fault::Unmapped(PhysAddr(0x0500_1000)));
}

#[test]
fn an_unknown_value_is_a_fault() {
    for (number, value, what) in [
        (0, 2, "the reset value"),
        (0x111, 1, "the address of the memory window"),
        (0x111, 0x0400_0000, "the address of the memory window"),
        (0x112, 2, "the mode of the memory"),
        (0x200, 1 << 19, "the address of the data"),
        (0x201, 1 << 18, "the number of data blocks"),
        (0x202, 0, "the mode of the data"),
        (0x203, 1, "the start of the data"),
    ] {
        let fault = Unit::new().try_write(number, value).unwrap_err();
        assert_eq!(fault, unsupported(what, value), "{number:#x}");
    }
}

#[test]
fn a_reset_removes_the_data() {
    let mut unit = Unit::with_stream(DATA, &part(0x67, &[1]));
    unit.write(0, 1);
    unit.write(0, 0);
    assert_eq!(unit.next_part(), None);
}
