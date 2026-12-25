//! See docs/design.md#video-library

mod stream;

use psp::video_library::{HostDecoder, Library};
use psp_core::video_decoder::{DecodeError, Picture, VideoDecoder};
use stream::{COLUMNS, LINES, key_picture, parameters, place, same_picture};

fn value(place: usize) -> u8 {
    ((place * 31) >> 3) as u8
}

fn first_picture() -> Vec<u8> {
    [parameters(), key_picture(value)].concat()
}

fn decoder() -> HostDecoder {
    HostDecoder::default()
}

fn decode(decoder: &mut impl VideoDecoder, stream: &[u8]) -> Result<Picture, DecodeError> {
    let mut picture = Picture::default();
    decoder.decode(stream, &mut picture).map(|()| picture)
}

fn expected() -> Picture {
    let (width, height) = (COLUMNS * 16, LINES * 16);
    let area = |size: usize, skip| {
        let (width, height) = (COLUMNS * size, LINES * size);
        (0..width * height)
            .map(|at| value(place((at % width, at / width), size, skip)))
            .collect()
    };
    Picture {
        width,
        height,
        brightness: area(16, 0),
        blue: area(8, 256),
        red: area(8, 320),
    }
}

#[test]
fn a_picture_is_complete_immediately() {
    assert_eq!(decode(&mut decoder(), &first_picture()), Ok(expected()));
}

#[test]
fn a_later_picture_uses_the_last_one() {
    let mut decoder = decoder();
    decode(&mut decoder, &first_picture()).unwrap();
    for number in 1..4 {
        let picture = decode(&mut decoder, &same_picture(number));
        assert_eq!(picture, Ok(expected()), "{number}");
    }
}

#[test]
fn a_damaged_stream_is_an_error_and_the_next_key_picture_is_good() {
    let mut decoder = decoder();
    let good = first_picture();
    let slice_type_9 = [parameters(), vec![0, 0, 1, 0x65, 0x85, 0x80]].concat();
    let no_parameters = key_picture(value);
    for stream in [&[][..], &good[..3], &no_parameters, &slice_type_9] {
        assert_eq!(decode(&mut decoder, stream), Err(DecodeError::Data));
        assert_eq!(decode(&mut decoder, &good), Ok(expected()));
        decoder.reset();
    }
}

#[test]
fn two_pictures_in_one_stream_are_not_supported() {
    let stream = [first_picture(), same_picture(1)].concat();
    let result = decode(&mut decoder(), &stream);
    assert!(matches!(result, Err(DecodeError::Unsupported(_))));
}

/// Fails at the first picture of each new one, and gives a number after that.
#[derive(Default)]
struct Panics {
    pictures: usize,
}

impl Library for Panics {
    fn decode(&mut self, stream: &[u8]) -> Result<Picture, DecodeError> {
        self.pictures += 1;
        assert!(!stream.is_empty(), "an invented failure");
        Ok(Picture {
            width: self.pictures,
            ..Picture::default()
        })
    }
}

#[test]
fn a_panic_of_the_library_does_not_stop_the_emulator() {
    let mut decoder = HostDecoder::<Panics>::default();
    let mut width = |stream: &[u8]| decode(&mut decoder, stream).map(|picture| picture.width);
    assert_eq!(width(&[1]), Ok(1));
    assert_eq!(width(&[1]), Ok(2));
    assert_eq!(width(&[]), Err(DecodeError::Lost));
    assert_eq!(width(&[1]), Ok(1), "a new decoder");
}
