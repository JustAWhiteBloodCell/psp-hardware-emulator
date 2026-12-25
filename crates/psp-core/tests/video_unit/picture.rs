//! See docs/hardware/video-decoder.md#emulation-with-a-decoder

use crate::{
    decoder::Call,
    player::{HEIGHT, Player, WIDTH, key_picture, picture, usual_picture},
};
use psp_core::{fault::Fault, video_decoder::DecodeError};

fn message(result: Result<(), Fault>) -> String {
    result.unwrap_err().to_string()
}

#[test]
fn the_decoder_gets_the_bytes_of_each_picture_once() {
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    player.play(&usual_picture()).unwrap();
    let calls = player.decoder.calls.take();
    // Zeros can be before each start code, and the decoder ignores them.
    let second = [vec![0; 2], usual_picture()].concat();
    let [Call::Reset, pictures @ ..] = &calls[..] else {
        panic!("a new unit must first remove all pictures of the decoder");
    };
    assert_eq!(pictures, [key_picture(), second].map(Call::Decode));
}

/// The program can write the next picture to the same place.
#[test]
fn the_unit_does_not_read_the_old_data_again_after_a_picture() {
    let mut player = Player::new();
    for stream in [key_picture(), usual_picture(), key_picture()] {
        player.play(&stream).unwrap();
    }
    let third = [vec![0; 2], key_picture()].concat();
    assert_eq!(player.decoder.calls.borrow()[3], Call::Decode(third));
}

#[test]
fn the_unit_counts_the_macroblocks() {
    let mut player = Player::new();
    player.start(&key_picture());
    for (last, place) in [0, 1, 2, 0x100, 0x101, 0x102].into_iter().enumerate() {
        player.next_macroblock().unwrap();
        assert_eq!(player.unit.read(2), place);
        assert_eq!(player.unit.read(0x336), u32::from(last == 5));
        assert_eq!(player.unit.read(0x337), 0);
    }
    let after = message(player.next_macroblock());
    assert!(after.contains("a macroblock after the number"), "{after}");
}

#[test]
fn a_damaged_picture_is_an_error_for_the_program() {
    let mut player = Player::fails_with(DecodeError::Data);
    player.play(&key_picture()).unwrap();
    assert_eq!(player.unit.read(0x337), 1);
    let warnings = player.unit.unit.warnings();
    let has_warning = warnings
        .iter()
        .any(|warning| warning.to_string().contains("found an error in a picture"));
    assert!(has_warning);
    player.decoder.error.take();
    player.play(&key_picture()).unwrap();
    assert_eq!(player.unit.read(0x337), 0, "the next picture");
}

#[test]
fn a_picture_that_the_decoder_cannot_do_stops_the_machine() {
    let mut player = Player::fails_with(DecodeError::Unsupported("a late picture"));
    let stop = message(player.play(&key_picture()));
    assert!(stop.contains("a late picture"), "{stop}");
}

#[test]
fn a_picture_with_a_different_size_stops_the_machine() {
    let mut player = Player::new();
    *player.decoder.picture.borrow_mut() = picture(WIDTH, HEIGHT + 1);
    let stop = message(player.play(&key_picture()));
    assert!(stop.contains("a different size"), "{stop}");
}

/// Later pictures can refer to it, so the decoder must not miss it.
#[test]
fn a_picture_that_is_not_complete_stops_the_machine() {
    let mut player = Player::new();
    player.start(&key_picture());
    player.next_macroblock().unwrap();
    let stop = message(player.unit.try_write(0x350, 0));
    assert!(stop.contains("ends at the macroblock"), "{stop}");
}

#[test]
fn an_unknown_layout_or_size_stops_the_machine() {
    let mut unit = Player::new().unit;
    for layout in [1, 2, 4] {
        let stop = message(unit.try_write(0x401, layout));
        assert!(stop.contains("interlaced"), "{stop}");
    }
    for size in [0, 0x0300, 0x0003, 0x1_0203] {
        let stop = message(unit.try_write(0x400, size));
        assert!(stop.contains("the size of a picture"), "{stop}");
    }
}

/// See docs/hardware/video-decoder.md#values-that-are-not-real
#[test]
fn a_value_that_is_not_real_has_a_warning() {
    let mut player = Player::new();
    player.start(&key_picture());
    assert_eq!(player.unit.read(0x303), 0);
    let warnings = player.unit.unit.warnings();
    let text = "gave 0 for the values of the macroblocks";
    assert!(warnings.iter().any(|one| one.to_string().contains(text)));
}
