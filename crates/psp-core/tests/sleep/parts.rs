//! Which parts keep their data.

use super::{
    board::{Blank, Board, START, origin},
    sections::sections,
};
use psp_core::{
    access::Access,
    address::PhysAddr,
    cpu::StopCause,
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
    video_decoder::{DecodeError, Picture, VideoDecoder},
};
use std::ops::Range;

/// The sections that a sleep does not make new. A section that is not in this list must be equal
/// to the one of a new machine.
pub const KEPT: [&str; 2] = ["main RAM", "syscon port"];

/// One write to each of these parts, and the name of its section.
const WRITES: [(&str, u32, u32); 16] = [
    ("scratchpad", 0x0001_0000, 1),
    ("graphics memory", 0x0400_0000, 1),
    ("shared RAM", 0x1FD0_0000, 1),
    ("interrupt controller", 0x1C30_0008, 1),
    ("system timers", 0x1C50_0000, 1 << 22 | 1000),
    ("DMA controller", 0x1C90_0030, 1),
    ("memory controller", 0x1D00_0030, 1),
    ("NAND", 0x1FF0_0000, 1),
    ("Memory Stick interface 1", 0x1D30_003C, 0x20),
    ("graphics engine", 0x1D40_010C, 4),
    ("graphics memory control", 0x1D50_0040, 1),
    ("ATA controller", 0x1D60_0010, 1),
    ("KIRK", 0x1DE0_002C, 0x1000),
    ("GPIO", 0x1E24_0018, 1),
    ("PWM", 0x1E30_0000, 1),
    ("I2C", 0x1E20_0008, 1),
];

/// The parts that the test changes in a different way.
const OTHERS: [&str; 5] = [
    "Memory Stick controller",
    "system registers",
    "CPU",
    "Media Engine CPU",
    "Media Engine local RAM",
];

/// The user gives this option one time for the run.
#[test]
fn the_option_of_the_video_unit_stays() {
    let mut board = Board::new();
    board.0.keep_video_unit_busy();
    board.fall_asleep();
    let video_unit = &mut board.0.media_engine.cpu.video_unit;
    assert_eq!(video_unit.read(0x200), Ok(0));
}

struct NoPicture;

impl VideoDecoder for NoPicture {
    fn decode(&mut self, _: &[u8], _: &mut Picture) -> Result<(), DecodeError> {
        Err(DecodeError::Data)
    }

    fn reset(&mut self) {}
}

/// With a decoder, the unit looks for the slice. This one has no data.
#[test]
fn the_video_decoder_stays() {
    let mut board = Board::new();
    board.0.connect_video_decoder(NoPicture);
    for _ in 0..2 {
        let machine = &mut board.0;
        let unit = &mut machine.media_engine.cpu.video_unit;
        let fault = unit.write(0x350, 2, &mut machine.bus).unwrap_err();
        assert!(fault.to_string().contains("a slice"), "{fault}");
        board.fall_asleep();
    }
}

pub fn change_each_part(board: &mut Board) {
    // This starts the Media Engine.
    board.write(0x1C10_0050, 1);
    board.run(20);
    for (_, at, value) in WRITES {
        board.write(at, value);
    }
    // This device has registers of 16 bits.
    board.0.bus.write16(PhysAddr(0x1D20_003C), 1).unwrap();
}

#[test]
fn each_part_that_is_not_kept_is_as_in_a_new_machine() {
    let new = sections(&Board::new().save(0));
    let mut board = Board::new();
    change_each_part(&mut board);
    let before = sections(&board.save(0));
    let names = WRITES.iter().map(|(name, _, _)| *name);
    for name in names.chain(OTHERS) {
        assert!(before[name] != new[name], "the write did not change {name}");
    }
    board.fall_asleep();
    let after = sections(&board.save(0));
    assert!(after.keys().eq(new.keys()));
    for (name, data) in &after {
        let is_kept = KEPT.contains(&name.as_str());
        assert!(is_kept || *data == new[name], "{name} kept data");
    }
}

#[test]
fn the_parts_with_power_keep_their_data() {
    const ERASED_PAGE: u32 = 64;
    let mut board = Board::new();
    board.write(0x0800_1000, 0x1234_5678);
    board.write(0x09FF_FFFC, 0x9ABC_DEF0);
    board.ask(0x23, &[0x0E, 1, 2, 3, 4]);
    board.ask(0x25, &[1, 2, 3, 4, 5, 6, 7, 8]);
    let scratchpad = board.ask(0x24, &[0x0E]);
    let parameter = board.ask(0x26, &[]);
    write_nand_page(&mut board, ERASED_PAGE);
    board.run(NAND_WRITE_STEPS);
    let changes = board.0.nand.changes();
    assert_eq!(changes.len(), 1);
    board.fall_asleep();
    board.press_power();
    board.release();
    assert_eq!(board.read(0x0800_1000), 0x1234_5678);
    assert_eq!(board.read(0x09FF_FFFC), 0x9ABC_DEF0);
    assert_eq!(board.ask(0x24, &[0x0E]), scratchpad);
    assert_eq!(board.ask(0x26, &[]), parameter);
    assert_eq!(board.0.nand.changes(), changes);
}

/// The port is not a part of the chip that has power.
#[test]
fn the_port_of_syscon_loses_its_data() {
    let mut board = Board::new();
    board.write(0x1E58_0000, 0xCF);
    board.ask(0x24, &[0x03]);
    board.fall_asleep();
    for (offset, value) in [(0x00, 0), (0x04, 0), (0x0C, 3)] {
        assert_eq!(board.read(0x1E58_0000 + offset), value, "{offset:#x}");
    }
}

/// More than the time of a write. See docs/hardware/nand.md#timing
pub const NAND_WRITE_STEPS: u32 = 50_000;

/// The buffers have only zeros, so the write changes the empty page.
pub fn write_nand_page(board: &mut Board, page: u32) {
    for (offset, value) in [(0x04, 1 << 7), (0x20, page << 10), (0x24, 0x303)] {
        board.write(0x1D10_1000 + offset, value);
    }
}

/// The contents of the block are then not known. See docs/hardware/nand.md#loss-of-the-power
#[test]
fn a_loss_of_the_power_during_a_change_of_the_nand_is_a_fault() {
    const PAGE: u32 = 64;
    let write = |board: &mut Board| write_nand_page(board, PAGE);
    let erase = |board: &mut Board| {
        for (offset, value) in [
            (0x04, 1 << 7),
            (0x08, 0x60),
            (0x0C, PAGE << 10),
            (0x08, 0xD0),
        ] {
            board.write(0x1D10_1000 + offset, value);
        }
    };
    let fault = Fault::Unsupported {
        device: "NAND",
        what: "a loss of the power during a change that starts at page",
        value: PAGE,
    };
    for start in [&write as &dyn Fn(&mut Board), &erase] {
        let mut board = Board::new();
        start(&mut board);
        let bytes = board.save(0);
        let load = || {
            Board(
                Board::new()
                    .0
                    .load_state(&origin(), &bytes)
                    .unwrap()
                    .machine,
            )
        };
        let stops = [
            board.try_to_sleep(),
            load().try_to_sleep(),
            load().try_to_switch_off(),
        ];
        for stop in stops {
            assert_eq!(stop.unwrap_err().cause, StopCause::Fault(fault));
        }
    }
}

#[test]
fn a_sleep_ends_a_read_of_the_nand() {
    const NAND: u32 = 0x1D10_1000;
    let mut board = Board::new();
    board.write(NAND + 0x24, 0x301);
    assert_eq!(board.read(NAND + 0x04), 0, "busy");
    board.fall_asleep();
    board.press_power();
    assert_eq!(board.read(NAND + 0x04), 1, "ready");
    board.run(NAND_WRITE_STEPS);
    assert_eq!(board.read(NAND + 0x38), 0, "no event");
    assert_eq!(board.read(0x1FF0_0000), 0, "no data");
}

type Move = fn(&mut Board);

/// The user can move the disc before the sleep and during it.
#[test]
fn a_console_that_wakes_up_sees_the_last_place_of_the_disc() {
    const DISC: u32 = 1 << 26;
    let remove = |board: &mut Board| board.0.remove_disc();
    let insert = |board: &mut Board| board.0.insert_disc(Box::new(Blank));
    let nothing = |_: &mut Board| {};
    let cases: [(&str, Move, Move, u32); 3] = [
        ("removed before", remove, nothing, 0),
        ("removed during the sleep", nothing, remove, 0),
        ("inserted during the sleep", remove, insert, DISC),
    ];
    for (name, before, during, expected) in cases {
        let mut board = Board::new();
        before(&mut board);
        board.fall_asleep();
        board.run(10);
        during(&mut board);
        board.press_power();
        board.run(START);
        assert_eq!(board.starts(), 1, "{name}");
        board.write(0x1E24_0040, DISC);
        assert_eq!(board.read(0x1E24_0004) & DISC, expected, "{name}");
    }
}

#[test]
fn the_disc_and_the_stick_stay() {
    const HAS_DISC: u32 = 1 << 26;
    const HAS_STICK: u32 = 1 << 21;
    let mut board = Board::new();
    board.fall_asleep();
    board.press_power();
    board.release();
    board.write(0x1E24_0040, HAS_DISC);
    assert_eq!(board.read(0x1E24_0004) & HAS_DISC, HAS_DISC);
    let buttons = board.ask(0x07, &[]);
    assert_eq!(buttons[2] >> 8 & HAS_STICK >> 16, HAS_STICK >> 16);
    let new = Board::new().read(0x1C10_0070);
    assert_eq!(board.read(0x1C10_0070), new, "the connection of the stick");
    // A load examines the disc and the stick.
    let bytes = board.save(0);
    assert!(Board::new().0.load_state(&origin(), &bytes).is_ok());
}

/// See docs/hardware/umd.md#sleep-of-the-drive
#[test]
fn pin_24_shows_that_the_drive_sleeps() {
    const DRIVE: u32 = 0x1D70_0000;
    const SLEEP: [u16; 6] = [0x011B, 0, 0x0050, 0, 0, 0];
    let mut board = Board::new();
    board.write(0x1E24_0040, 1 << 24);
    let pin = |board: &mut Board| board.read(0x1E24_0004) >> 24;
    board.ask(0x4B, &[1]);
    assert_eq!(pin(&mut board), 1);
    board.0.bus.write8(PhysAddr(DRIVE + 7), 0xA0).unwrap();
    for word in SLEEP {
        board.0.bus.write16(PhysAddr(DRIVE), word).unwrap();
    }
    assert_eq!(pin(&mut board), 0);
    let bytes = board.save(0);
    let loaded = Board::new().0.load_state(&origin(), &bytes).unwrap();
    assert_eq!(pin(&mut Board(loaded.machine)), 0);
    board.fall_asleep();
    board.press_power();
    board.write(0x1E24_0040, 1 << 24);
    board.ask(0x4B, &[1]);
    assert_eq!(pin(&mut board), 1, "a sleep of the console ends it");
}

const PICTURE: PhysAddr = PhysAddr(0x0800_3000);

/// Its pixels are in the main RAM, but the GPU keeps them until the engine asks for them.
struct Gpu;

impl Renderer for Gpu {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        memory.write(PICTURE, [1, 2, 3, 4])
    }
}

#[test]
fn the_main_ram_gets_the_pixels_of_the_gpu() {
    let list = [
        0x1008_0000,
        0x0100_2000,
        0x1280_0100,
        0x9D04_0200,
        0xD500_0000 | 271 << 10 | 479,
        0x0400_0001,
    ];
    let mut board = Board::with_renderer(Box::new(Gpu));
    for (at, command) in (0x0800_1000..).step_by(4).zip(list) {
        board.write(at, command);
    }
    for (offset, value) in [(0x108, 0x0800_1000), (0x10C, 0x0800_1018), (0x100, 1)] {
        board.write(0x1D40_0000 + offset, value);
    }
    assert_eq!(board.read(PICTURE.0), 0);
    board.fall_asleep();
    assert_eq!(board.read(PICTURE.0), 0x0403_0201);
}

/// The user must see the warnings and the text from before the sleep at the end of the run.
#[test]
fn the_report_of_the_run_stays() {
    let mut board = Board::new();
    board.read(0x1C10_0090);
    board.ask(0x22, &[1, 0, 0, 0]);
    let send = [(0x24, 1), (0x28, 0), (0x2C, 0x60), (0x30, 0x301)];
    for (offset, value) in send.into_iter().chain([(0x00, 0x41)]) {
        board.write(0x1E4C_0000 + offset, value);
    }
    let texts = |board: &Board| -> Vec<String> {
        board.0.warnings().iter().map(ToString::to_string).collect()
    };
    let alarm = "syscon: the alarm does not ring at 0x1";
    let fuse = "system registers: gave an artificial fuse ID for the register 0x90";
    assert_eq!(texts(&board), [alarm, fuse]);
    for count in ["", " (2 times)"] {
        board.fall_asleep();
        let earlier = format!("before a loss of the power: {fuse}{count}");
        assert_eq!(texts(&board), [alarm.to_owned(), earlier]);
        board.press_power();
        board.release();
        board.read(0x1C10_0090);
    }
    let bytes = board.save(0);
    let loaded = Board::new().0.load_state(&origin(), &bytes).unwrap();
    assert_eq!(loaded.machine.warnings(), board.0.warnings());
    assert_eq!(board.0.take_debug_text(), b"A");
}
