//! The buffer between the emulated console and the sound device of the host.

use psp::sound::Buffer;

/// The words in one frame at 44,100 Hz.
const FRAME: usize = 735;
const LARGEST: usize = 6300;

#[test]
fn an_empty_buffer_gets_a_short_silence_first() {
    let mut buffer = Buffer::default();
    assert_eq!(buffer.silence_before(0, FRAME, 44_100), Some(2205));
    assert_eq!(buffer.silence_before(0, FRAME, 48_000), Some(2400));
}

/// SDL keeps some words when it converts the rate, so the number does not become 0 again.
#[test]
fn the_last_words_in_sdl_are_an_empty_buffer() {
    let mut buffer = Buffer::default();
    assert_eq!(buffer.silence_before(7, FRAME, 44_100), Some(2205));
}

#[test]
fn a_buffer_with_sound_gets_no_silence() {
    let mut buffer = Buffer::default();
    assert_eq!(buffer.silence_before(FRAME, FRAME, 44_100), Some(0));
    let queued = LARGEST - FRAME;
    assert_eq!(buffer.silence_before(queued, FRAME, 44_100), Some(0));
    assert_eq!(buffer.warning(), None);
}

/// A host that plays too slowly loses some sound, so that the sound is not late.
#[test]
fn a_full_buffer_loses_the_new_sound_and_tells_it() {
    let mut buffer = Buffer::default();
    let queued = LARGEST - FRAME + 1;
    for _ in 0..2 {
        assert_eq!(buffer.silence_before(queued, FRAME, 44_100), None);
    }
    let text = buffer.warning().unwrap();
    assert!(text.contains("1470 samples"), "{text}");
}
