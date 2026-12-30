//! Syscon controls the power and the reset of the UMD drive.
//! See docs/hardware/syscon.md#power-and-reset-of-the-umd-drive

use super::{board::Board, sections::sections};
use psp_core::{access::Access, address::PhysAddr};

const RESET_DEVICE: u8 = 0x32;
const SWITCH_UMD: u8 = 0x4B;
const HOLD: u8 = 0x82;
const END: u8 = 0x02;

const DRIVE: u32 = 0x1D70_0000;
const SIGNATURE: [u8; 4] = [0x01, 0x01, 0x14, 0xEB];

fn signature(board: &mut Board) -> [u8; 4] {
    [2, 3, 4, 5].map(|offset| board.0.bus.read8(PhysAddr(DRIVE + offset)).unwrap())
}

fn drive(board: &mut Board) -> Vec<u8> {
    sections(&board.save(0)).remove("ATA drive").unwrap()
}

/// The drive now waits for a packet, so it does not show its signature.
fn start_a_packet(board: &mut Board) {
    board.0.bus.write8(PhysAddr(DRIVE + 7), 0xA0).unwrap();
}

/// The driver of 6.61 does this at each start, and then reads the signature.
#[test]
fn the_drive_loses_its_state_without_power_and_in_a_reset() {
    for (command, value) in [(SWITCH_UMD, 0), (RESET_DEVICE, HOLD)] {
        let mut board = Board::new();
        board.ask(SWITCH_UMD, &[1]);
        let new = drive(&mut board);
        start_a_packet(&mut board);
        assert!(drive(&mut board) != new);
        board.ask(command, &[value]);
        assert!(drive(&mut board) == new, "{command:#x}");
        assert_eq!(signature(&mut board), SIGNATURE);
    }
}

/// The drive has power already, and nothing holds it.
#[test]
fn the_drive_keeps_its_state_with_power() {
    for (command, value) in [(SWITCH_UMD, 1), (RESET_DEVICE, END)] {
        let mut board = Board::new();
        board.ask(SWITCH_UMD, &[1]);
        start_a_packet(&mut board);
        let before = drive(&mut board);
        board.ask(command, &[value]);
        assert!(drive(&mut board) == before, "{command:#x}");
    }
}
