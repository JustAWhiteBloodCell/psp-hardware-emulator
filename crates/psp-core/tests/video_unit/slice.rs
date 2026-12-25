//! See docs/hardware/video-decoder.md#emulation-with-a-decoder

use crate::{
    decoder::Invented,
    stream::{DATA, Unit, part},
};
use psp_core::fault::Fault;
use std::{cell::RefCell, rc::Rc};

pub const KEY_SLICE: u8 = 0x65;
pub const SLICE: u8 = 0x41;

fn start_slice(stream: &[u8], has_decoder: bool) -> Result<(), Fault> {
    let mut unit = Unit::with_stream(DATA, stream);
    if has_decoder {
        unit.unit
            .connect(Rc::new(RefCell::new(Invented::default())));
    }
    unit.next_part().unwrap();
    unit.start_header();
    unit.bits(3);
    unit.try_write(0x350, 2)
}

fn message(result: Result<(), Fault>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn a_picture_without_a_decoder_stops_the_machine() {
    let stream = part(KEY_SLICE, &[0x80, 0x55]);
    assert_eq!(
        message(start_slice(&stream, false)),
        "video unit does not support a picture without a decoder, with the first byte 0x65"
    );
    assert_eq!(start_slice(&stream, true), Ok(()));
}

#[test]
fn a_picture_of_two_slices_stops_the_machine() {
    let later = part(SLICE, &[0x40, 0x55]);
    let two = [part(SLICE, &[0x80, 0x55]), later.clone()].concat();
    for stream in [later, two] {
        let message = message(start_slice(&stream, true));
        assert!(message.contains("more than one slice"), "{message}");
    }
}

/// A small picture leaves the end of an older one in the memory.
#[test]
fn an_older_picture_after_the_slice_is_not_a_second_slice() {
    let old = part(KEY_SLICE, &[0x88, 0x55]);
    let stream = [part(SLICE, &[0x80, 0x55]), old].concat();
    assert_eq!(start_slice(&stream, true), Ok(()));
}

#[test]
fn only_a_slice_starts_a_picture() {
    let message = message(start_slice(&part(0x67, &[0x80, 0x55]), true));
    assert!(message.contains("a slice with the first byte 0x67"));
}
