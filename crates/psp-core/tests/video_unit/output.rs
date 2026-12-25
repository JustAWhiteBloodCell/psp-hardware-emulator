//! See docs/hardware/video-decoder.md#output

use crate::player::{HEIGHT, Player, WIDTH, key_picture, picture};
use psp_core::{access::Access, address::PhysAddr, fault::Fault};

/// `OUTPUT` of the player in the usual form.
const BUFFERS: [u32; 4] = [0x2000, 0xA000, 0x3_2000, 0x3_6000];
const RIGHT_HALF: u32 = 0x8_0000;

/// The address of a byte. A line has 16 bytes, and `height` is the number of lines in a column.
fn place(buffers: [u32; 2], (x, y): (usize, usize), height: usize) -> PhysAddr {
    let half = if x / 16 % 2 == 0 { 0 } else { RIGHT_HALF };
    let offset = x / 32 * height * 16 + y / 2 * 16 + x % 16;
    PhysAddr(buffers[y % 2] + half + offset as u32)
}

#[test]
fn the_picture_goes_into_the_eight_buffers() {
    let mut player = Player::new();
    player.play(&key_picture()).unwrap();
    let picture = picture(WIDTH, HEIGHT);
    let bus = &mut player.unit.bus;
    let (width, height) = (picture.width, picture.height);
    for (at, &byte) in picture.brightness.iter().enumerate() {
        let from = place(
            [BUFFERS[0], BUFFERS[1]],
            (at % width, at / width),
            height / 2,
        );
        assert_eq!(bus.read8(from), Ok(byte), "brightness {at}");
    }
    for (at, (&blue, &red)) in picture.blue.iter().zip(&picture.red).enumerate() {
        let (x, y) = (at % (width / 2) * 2, at / (width / 2));
        for (x, byte) in [(x, blue), (x + 1, red)] {
            let from = place([BUFFERS[2], BUFFERS[3]], (x, y), height / 4);
            assert_eq!(bus.read8(from), Ok(byte), "color {at}");
        }
    }
}

#[test]
fn a_damaged_picture_does_not_change_the_buffers() {
    let mut player = Player::fails_with(psp_core::video_decoder::DecodeError::Data);
    player.play(&key_picture()).unwrap();
    for at in (0..0x100).step_by(4) {
        assert_eq!(player.unit.bus.read32(PhysAddr(BUFFERS[0] + at)), Ok(0));
    }
}

#[test]
fn an_unknown_address_is_a_fault() {
    let fault = Player::new().unit.try_write(0x417, 1 << 19).unwrap_err();
    let expected = Fault::Unsupported {
        device: "video unit",
        what: "the address of a picture",
        value: 1 << 19,
    };
    assert_eq!(fault, expected);
}
