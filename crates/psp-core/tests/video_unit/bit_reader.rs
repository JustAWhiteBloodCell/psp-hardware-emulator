//! See docs/hardware/video-decoder.md#bit-reader

use crate::stream::{Bits, DATA, Unit, part};
use psp_core::fault::Fault;

fn header(data: &[u8]) -> Unit {
    let mut unit = Unit::with_stream(DATA, &part(0x67, data));
    assert_eq!(unit.next_part(), Some(0x67));
    unit.start_header();
    unit
}

#[test]
fn the_reader_gives_the_bits_with_the_high_bit_first() {
    let fields = [
        (1, 1),
        (8, 0xA5),
        (3, 2),
        (32, 0x1234_5678),
        (24, 0x00FE_DCBA),
        (4, 9),
    ];
    let bits = fields
        .iter()
        .fold(Bits::default(), |bits, &(count, value)| {
            bits.put(count, value)
        });
    let mut unit = header(&bits.bytes());
    for (count, value) in fields {
        assert_eq!(unit.bits(count), value, "{count} bits");
    }
}

#[test]
fn the_reader_finds_each_part_of_the_stream() {
    let mut stream = vec![0, 0, 0];
    stream.extend(part(0x67, &[0x42, 0x11]));
    stream.extend(part(0x68, &[]));
    stream.push(0);
    stream.extend(part(0x65, &[0x99]));
    let mut unit = Unit::with_stream(DATA, &stream);
    assert_eq!(unit.next_part(), Some(0x67));
    unit.start_header();
    assert_eq!(unit.bits(8), 0x42);
    assert_eq!(unit.next_part(), Some(0x68));
    assert_eq!(unit.next_part(), Some(0x65));
    unit.start_header();
    assert_eq!(unit.bits(8), 0x99);
    assert_eq!(unit.next_part(), None);
}

/// The stream has a byte with the value 3 after two bytes with the value 0.
#[test]
fn the_reader_removes_the_additional_bytes() {
    let data = [0, 0, 1, 0, 0, 0, 0, 0, 3, 7, 0, 3];
    let mut unit = header(&data);
    for byte in data {
        assert_eq!(unit.bits(8), byte.into());
    }
}

#[test]
fn the_end_of_a_part_gives_zeros_and_a_sign() {
    let mut stream = part(0x67, &[0xFF]);
    stream.extend(part(0x68, &[0xEE]));
    let mut unit = Unit::with_stream(DATA, &stream);
    unit.next_part();
    unit.start_header();
    assert_eq!(unit.bits(8), 0xFF);
    assert_eq!(unit.read(0x363), 0);
    // The two zeros of the start code are not a sign.
    assert_eq!(unit.bits(16), 0);
    assert_eq!(unit.read(0x363), 0);
    assert_eq!(unit.bits(1), 0);
    assert_eq!(unit.read(0x363), 1);
    let warnings = unit.unit.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(unit.next_part(), Some(0x68), "the next part stays complete");
    unit.start_header();
    assert_eq!(unit.read(0x363), 0);
}

/// The firmware does this after each header.
#[test]
fn a_read_of_no_bits_changes_nothing() {
    let mut unit = header(&[0x5A]);
    assert_eq!(unit.bits(4), 5);
    unit.write(0x360, 0);
    assert_eq!(unit.bits(4), 0xA);
}

#[test]
fn an_unknown_number_is_a_fault() {
    let unsupported = |what, value| Fault::Unsupported {
        device: "video unit",
        what,
        value,
    };
    let mut unit = header(&[1]);
    let fault = unit.try_write(0x360, 33).unwrap_err();
    assert_eq!(fault, unsupported("the number of bits", 33));
    for mode in [2, 3] {
        let fault = unit.try_write(0x350, mode).unwrap_err();
        assert_eq!(fault, unsupported("the mode of the bit reader", mode));
    }
}

#[test]
fn a_read_outside_a_header_is_a_fault() {
    let mut unit = Unit::with_stream(DATA, &part(0x67, &[1]));
    unit.next_part();
    assert!(unit.try_write(0x360, 8).is_err());
}
