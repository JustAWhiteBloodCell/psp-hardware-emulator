//! The reset of the main chip by syscon. See docs/hardware/syscon.md#reset-of-the-main-chip

use super::{
    board::{Board, START, origin},
    parts::{KEPT, NAND_WRITE_STEPS, change_each_part, write_nand_page},
    sections::sections,
};
use psp_core::{access::Access, address::PhysAddr, syscon::Power};

const MODES: [u8; 2] = [0x01, 0x41];
const START_REASON: u8 = 0x0E;
const SWITCH_UMD: u8 = 0x4B;
const SWITCH_STICK: u8 = 0x4C;
const STICK_CONTROL: PhysAddr = PhysAddr(0x1D20_003C);
const STICK: &str = "Memory Stick controller";

#[test]
fn the_program_starts_again_with_the_boot_rom() {
    for mode in MODES {
        let mut board = Board::new();
        board.run(START);
        board.0.bus.memory.hide_boot_rom();
        board.reset(mode);
        assert!(board.0.bus.memory.has_boot_rom());
        assert_eq!(board.0.power(), Power::On);
        assert_eq!(board.starts(), 1, "the main RAM lost its data");
        board.run(START);
        assert_eq!(board.starts(), 2, "{mode:#x}");
    }
}

/// `run` has other loops than `step`.
#[test]
fn the_long_run_gives_the_same_result() {
    let [mut long, mut short] = [(); 2].map(|()| {
        let mut board = Board::new();
        board.run(START);
        board.request(0x32, &[1]);
        board
    });
    long.0.run(&mut 0, 100).unwrap();
    short.run(100);
    assert_eq!(long.starts(), 2);
    assert!(long.save(0) == short.save(0));
}

/// Bit 7 is for a resume. After a reset, the main RAM has no sleeping firmware.
#[test]
fn syscon_tells_that_a_reset_started_the_console() {
    let mut board = Board::new();
    board.reset(1);
    assert_eq!(board.ask(START_REASON, &[])[1], 0x8204);
    board.fall_asleep();
    board.press_power();
    board.release();
    assert_eq!(board.ask(START_REASON, &[])[1], 0x8280);
    board.reset(1);
    assert_eq!(board.ask(START_REASON, &[])[1], 0x8204);
}

#[test]
fn each_part_of_the_main_chip_is_as_in_a_new_machine() {
    let new = sections(&Board::new().save(0));
    let mut board = Board::new();
    change_each_part(&mut board);
    board.reset(1);
    let after = sections(&board.save(0));
    assert!(after.keys().eq(new.keys()));
    for (name, data) in &after {
        let is_kept = KEPT.contains(&name.as_str());
        assert!(is_kept || *data == new[name], "{name} kept data");
    }
}

/// Syscon has a different command for the power of each of them.
#[test]
fn the_drive_and_the_stick_keep_their_power() {
    const DRIVE_HAS_POWER: u32 = 1 << 24;
    let mut expected = Board::new();
    expected.ask(SWITCH_STICK, &[1]);
    let expected = sections(&expected.save(0));
    let mut board = Board::new();
    board.ask(SWITCH_UMD, &[1]);
    board.ask(SWITCH_STICK, &[1]);
    board.0.bus.write16(STICK_CONTROL, 1).unwrap();
    board.reset(1);
    assert!(sections(&board.save(0))[STICK] == expected[STICK]);
    board.write(0x1E24_0040, DRIVE_HAS_POWER);
    assert_eq!(board.read(0x1E24_0004), DRIVE_HAS_POWER);
}

/// The pin for the disc power belongs to the main chip. The drive keeps the rest of its state.
#[test]
fn a_reset_switches_the_disc_power_off() {
    const DISC_POWER: u32 = 1 << 25;
    let drive = |board: &mut Board| sections(&board.save(0)).remove("ATA drive").unwrap();
    let mut board = Board::new();
    let without_power = drive(&mut board);
    // The request changes the outputs, so the power goes on after it.
    board.request(0x32, &[1]);
    board.write(0x1E24_0000, 1 << 3 | DISC_POWER);
    board.write(0x1E24_0008, DISC_POWER);
    assert!(drive(&mut board) != without_power);
    board.run(1);
    assert!(drive(&mut board) == without_power);
}

#[test]
fn syscon_and_the_nand_keep_their_data() {
    let mut board = Board::new();
    board.ask(0x23, &[0x0E, 1, 2, 3, 4]);
    board.ask(0x25, &[1, 2, 3, 4, 5, 6, 7, 8]);
    let scratchpad = board.ask(0x24, &[0x0E]);
    let parameter = board.ask(0x26, &[]);
    write_nand_page(&mut board, 64);
    board.run(NAND_WRITE_STEPS);
    let changes = board.0.nand.changes();
    assert_eq!(changes.len(), 1);
    board.reset(1);
    assert_eq!(board.ask(0x24, &[0x0E]), scratchpad);
    assert_eq!(board.ask(0x26, &[]), parameter);
    assert_eq!(board.0.nand.changes(), changes);
}

/// The contents of the page are then not known.
#[test]
fn a_reset_during_a_write_of_the_nand_is_a_fault() {
    let mut board = Board::new();
    write_nand_page(&mut board, 64);
    assert!(board.try_to_reset(1).is_err());
}

#[test]
fn the_user_sees_that_a_reset_has_guesses() {
    let mut board = Board::new();
    board.reset(0x41);
    let bytes = board.save(0);
    let loaded = Board::new().0.load_state(&origin(), &bytes).unwrap();
    for machine in [&board.0, &loaded.machine] {
        let texts: Vec<_> = machine.warnings().iter().map(ToString::to_string).collect();
        let expected = "syscon: guessed which memories keep their data in the reset 0x41";
        assert_eq!(texts, [expected]);
    }
}
