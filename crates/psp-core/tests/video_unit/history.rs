//! See docs/hardware/video-decoder.md#saved-state-of-a-video

use crate::{
    decoder::{Call, Invented},
    player::{Player, key_picture, usual_picture},
    slice::KEY_SLICE,
    stream::part,
};
use psp_core::{
    media_engine::MediaEngine,
    saved_state::{SectionId, StateError, StateFile},
    system_registers::SystemRegisters,
    video_decoder::DecodeError,
};
use std::{cell::RefCell, mem, rc::Rc};

/// The history does not have space for five of these pictures.
const LARGE: usize = 900 << 10;

fn new_engine() -> MediaEngine {
    MediaEngine::new(Rc::new(RefCell::new(SystemRegisters::new(0x14))))
}

fn transfer(engine: &mut MediaEngine, file: &mut StateFile<'_>) -> Result<(), StateError> {
    let owner = SectionId {
        name: "system registers",
        version: 1,
    };
    file.section(owner, |_| Ok(()))?;
    engine.saved_state(file)
}

/// The new unit has a new decoder, which knows no picture.
fn reload(player: &mut Player) {
    let mut engine = new_engine();
    engine.cpu.video_unit = mem::take(&mut player.unit.unit);
    let mut file = StateFile::save();
    transfer(&mut engine, &mut file).unwrap();
    let bytes = file.into_bytes().unwrap();
    let mut engine = new_engine();
    transfer(&mut engine, &mut StateFile::load(&bytes).unwrap()).unwrap();
    player.unit.unit = engine.cpu.video_unit;
    let decoder = Invented {
        calls: Rc::default(),
        ..player.decoder.clone()
    };
    player
        .unit
        .unit
        .connect(Rc::new(RefCell::new(decoder.clone())));
    player.decoder = decoder;
}

/// The calls without the zeros before a start code.
fn calls(player: &Player) -> Vec<Call> {
    let strip = |call| match call {
        Call::Decode(bytes) => {
            let zeros = bytes.iter().take_while(|&&byte| byte == 0).count();
            Call::Decode(bytes[zeros.saturating_sub(2)..].to_vec())
        }
        Call::Reset => Call::Reset,
    };
    player.decoder.calls.take().into_iter().map(strip).collect()
}

#[test]
fn a_new_decoder_gets_all_pictures_since_the_key_picture() {
    let mut player = Player::new();
    let (key, usual) = (key_picture(), usual_picture());
    for stream in [&key, &usual, &key, &usual] {
        player.play(stream).unwrap();
    }
    let mut expected = vec![Call::Reset];
    expected.extend([&key, &usual, &key, &usual].map(|one| Call::Decode(one.clone())));
    assert_eq!(calls(&player), expected);
    reload(&mut player);
    assert_eq!(calls(&player), []);
    player.play(&usual).unwrap();
    let mut expected = vec![Call::Reset];
    expected.extend([&key, &usual, &usual].map(|one| Call::Decode(one.clone())));
    assert_eq!(calls(&player), expected);
    player.play(&usual).unwrap();
    assert_eq!(calls(&player), [Call::Decode(usual)], "only one time");
}

/// Many streams have the parameters only at their start.
#[test]
fn a_new_decoder_gets_the_older_parameters_first() {
    let key = part(KEY_SLICE, &[0x80, 0x55]);
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    player.play(&key).unwrap();
    reload(&mut player);
    player.play(&usual_picture()).unwrap();
    let [Call::Reset, Call::Decode(first), Call::Decode(_)] = &calls(&player)[..] else {
        panic!("other calls");
    };
    assert!(first.starts_with(&part(0x67, &[1])));
    assert!(first.ends_with(&key));
}

#[test]
fn a_key_picture_after_a_load_needs_no_older_picture() {
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    reload(&mut player);
    player.play(&key_picture()).unwrap();
    let expected = [Call::Reset, Call::Decode(key_picture())];
    assert_eq!(calls(&player), expected);
}

#[test]
fn a_damaged_picture_in_the_history_is_not_a_new_error() {
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    *player.decoder.error.borrow_mut() = Some(DecodeError::Data);
    player.play(&usual_picture()).unwrap();
    reload(&mut player);
    player.play(&usual_picture()).unwrap();
    assert_eq!(calls(&player).len(), 4, "a reset and three pictures");
}

/// A decoder can give a picture with invented pixels here. This is also the case of an old state
/// without the pictures.
#[test]
fn a_picture_before_the_first_key_picture_is_an_error() {
    let mut player = Player::new();
    for _ in 0..2 {
        player.play(&usual_picture()).unwrap();
        assert_eq!(player.unit.read(0x337), 1);
        reload(&mut player);
    }
    assert_eq!(calls(&player), []);
    player.play(&key_picture()).unwrap();
    assert_eq!(player.unit.read(0x337), 0);
}

/// Its older pictures are absent, so it gets them again.
#[test]
fn a_decoder_that_lost_its_pictures_gets_them_again() {
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    *player.decoder.error.borrow_mut() = Some(DecodeError::Lost);
    player.play(&usual_picture()).unwrap();
    assert_eq!(player.unit.read(0x337), 1, "an error for the program");
    player.decoder.error.take();
    player.decoder.calls.take();
    player.play(&usual_picture()).unwrap();
    assert_eq!(calls(&player).len(), 4, "a reset and three pictures");
    assert_eq!(player.unit.read(0x337), 0);
}

/// The video continues, but a state of it cannot.
#[test]
fn a_history_that_is_too_long_stops_the_machine_only_after_a_load() {
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    let large = part(0x41, &[vec![0x80], vec![0x55; LARGE]].concat());
    for _ in 0..5 {
        player.play(&large).unwrap();
    }
    let warnings = player.unit.unit.warnings();
    let text = "cannot continue the video from a saved state";
    assert!(warnings.iter().any(|one| one.to_string().contains(text)));
    reload(&mut player);
    let stop = player.play(&usual_picture()).unwrap_err().to_string();
    assert!(stop.contains("a new decoder in a long video"), "{stop}");
}

#[test]
fn the_next_key_picture_ends_a_long_history() {
    let mut player = Player::new();
    let large = part(0x41, &[vec![0x80], vec![0x55; LARGE]].concat());
    player.play(&key_picture()).unwrap();
    for _ in 0..5 {
        player.play(&large).unwrap();
    }
    player.play(&key_picture()).unwrap();
    reload(&mut player);
    player.play(&usual_picture()).unwrap();
    assert_eq!(calls(&player).len(), 3);
}
