//! See docs/hardware/audio.md#sound-for-the-host

use psp::volume::Volume;

const ZERO_DB: Option<u8> = Some(0x79);

/// The left sample is in the low half of the word.
fn word(left: i16, right: i16) -> u32 {
    u32::from(left as u16) | u32::from(right as u16) << 16
}

#[test]
fn zero_db_does_not_change_a_sample() {
    let volume = Volume::new([ZERO_DB; 2]);
    for sample in [word(i16::MIN, i16::MAX), word(1, -1), 0] {
        assert_eq!(volume.apply(sample), sample);
    }
}

/// 1 dB is the factor 0.8913, and 20 dB is the factor 0.1.
#[test]
fn each_step_is_1_db() {
    let volume = Volume::new([Some(0x78), Some(0x65)]);
    assert_eq!(volume.apply(word(10_000, -10_000)), word(8_913, -1_000));
}

#[test]
fn a_mute_is_silent_on_its_side() {
    let volume = Volume::new([None, ZERO_DB]);
    assert_eq!(volume.apply(word(5, 6)), word(0, 6));
    assert_eq!(Volume::new([None; 2]).apply(word(-5, 6)), 0);
}

/// 6 dB is the factor 1.995.
#[test]
fn a_loud_sample_stays_in_its_range() {
    let volume = Volume::new([Some(0x7F); 2]);
    assert_eq!(volume.apply(word(1_000, -1_000)), word(1_995, -1_995));
    let largest = word(i16::MAX, i16::MIN);
    assert_eq!(volume.apply(word(20_000, -20_000)), largest);
}
