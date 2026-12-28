//! The engine uses the four ranges of the graphics memory.
//! See docs/hardware/graphics-memory.md#second-range.

use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::{
    graphics_engine::texture_memory,
    graphics_memory::{GraphicsMemory, Width},
};

const FIRST: u32 = 0x0400_0000;
const SECOND: u32 = 0x0420_0000;
const THIRD: u32 = 0x0440_0000;
const FOURTH: u32 = 0x0460_0000;
const AFTER: u32 = 0x0480_0000;
const MAIN_RAM: u32 = 0x0810_0000;
const DRAW: u32 = 0x0400_0001;

fn set_width(memory: &mut Memory, width: u32) {
    let mut registers = GraphicsMemory::new(memory);
    registers.write(0x80, width / 2, memory).unwrap();
    registers.write(0x70, 0, memory).unwrap();
}

/// Each 32 bits of the first range have their offset.
fn numbered(bench: &mut Bench) {
    let bytes = bench.memory.slice_mut(PhysAddr(FIRST), 0x20_0000).unwrap();
    for (offset, word) in (0_u32..).step_by(4).zip(bytes.as_chunks_mut::<4>().0) {
        *word = offset.to_le_bytes();
    }
}

/// Copies one line of 16 pixels with 32 bits.
fn copy(source: u32, destination: u32) -> [u32; 9] {
    let high = |command: u32, at: u32| command << 24 | (at >> 24) << 16 | 0x10;
    [
        0xB200_0000 | source & 0xFF_FFFF,
        high(0xB3, source),
        0xB400_0000 | destination & 0xFF_FFFF,
        high(0xB5, destination),
        0xEB00_0000,
        0xEC00_0000,
        0xEE00_000F,
        0xEA00_0001,
        END,
    ]
}

fn word(bench: &Bench, at: u32) -> u32 {
    u32::from_le_bytes(bench.memory.read(PhysAddr(at)).unwrap())
}

/// Source [8] of the page has copies that start in one range and end in the next one.
#[test]
fn a_copy_can_start_in_one_range_and_end_in_the_next_one() {
    let mut bench = Bench::new();
    numbered(&mut bench);
    set_width(&mut bench.memory, 0x400);
    let cases = [
        (SECOND, 0x1F_FFE0, 0x2040),
        (THIRD, 0x1F_DFA0, 0),
        (FOURTH, 0x1F_FFE0, 0x2040),
    ];
    for (border, last, first) in cases {
        bench.run(&copy(border - 32, MAIN_RAM)).unwrap();
        for offset in (0..32).step_by(4) {
            let before = word(&bench, MAIN_RAM + offset);
            let after = word(&bench, MAIN_RAM + 32 + offset);
            assert_eq!((before, after), (last + offset, first + offset));
        }
    }
    bench.store(MAIN_RAM, &[7; 16]);
    bench.run(&copy(MAIN_RAM, FOURTH - 32)).unwrap();
    let changed = [0x1F_FFE0, 0x1F_FFFC, 0x2040, 0x205C].map(|at| word(&bench, FIRST + at));
    assert_eq!(changed, [7; 4]);
    let beside = [0x1F_FFDC, 0x203C, 0x2060].map(|at| word(&bench, FIRST + at));
    assert_eq!(beside, [0x1F_FFDC, 0x203C, 0x2060]);
}

/// We do not know what a console does with them. The same addresses in one range are the same bytes.
#[test]
fn a_line_that_changes_its_source_through_a_range_is_a_fault() {
    let cases = [
        // The place of the second range is 0x2040, and the line has the bytes 0x40 to 0x7F.
        (SECOND, FIRST + 0x2020, true),
        (FIRST + 0x2000, SECOND + 0x20, true),
        (THIRD, FIRST + 0x20, true),
        (SECOND, FIRST + 0x3000, false),
        (THIRD, FIRST, false),
        (SECOND, SECOND, false),
    ];
    for (source, destination, is_fault) in cases {
        let mut bench = Bench::new();
        set_width(&mut bench.memory, 0x400);
        let result = bench.run(&copy(source, destination));
        assert_eq!(result.is_err(), is_fault, "{source:#x}, {destination:#x}");
        if let Err(fault) = result {
            assert!(fault.to_string().contains("overlap"), "{fault}");
        }
    }
}

#[test]
fn a_texture_can_start_in_each_range() {
    let mut bench = Bench::new();
    numbered(&mut bench);
    set_width(&mut bench.memory, 0x400);
    let first_and_last = |at: u32| {
        let bytes = texture_memory::read(&bench.memory, PhysAddr(at), 64).unwrap();
        let words = bytes.as_chunks().0;
        [words[0], words[8]].map(u32::from_le_bytes)
    };
    assert_eq!(first_and_last(FIRST), [0, 0x20]);
    assert_eq!(first_and_last(SECOND), [0x2040, 0x2060]);
    assert_eq!(first_and_last(THIRD), [0, 0x20]);
    assert_eq!(first_and_last(FOURTH), [0x2040, 0x2000]);
    let at = PhysAddr(AFTER - 32);
    let result = texture_memory::read(&bench.memory, at, 64);
    assert_eq!(result.unwrap_err(), Fault::Unmapped(at));
}

/// A color buffer of 32 bits at the start of the second block, 0x4000.
const TARGET: [u32; 9] = [
    BASE,
    0x0100_2000,
    // Through mode, with texture coordinates and positions of 16 bits.
    0x1280_0102,
    0x9C00_4000,
    0x9D04_0010,
    0x9E10_0000,
    0x9F04_0010,
    0xD200_0003,
    0xD500_0000 | 15 << 10 | 15,
];

fn drawn() -> (Bench, Recorder) {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    let mut bench = Bench::with_engine(engine);
    set_width(&mut bench.memory, 0x400);
    bench.run(&[&TARGET[..], &[DRAW, END]].concat()).unwrap();
    (bench, recorder)
}

fn write_backs(recorder: &Recorder) -> usize {
    let calls = recorder.take();
    calls
        .iter()
        .filter(|&call| *call == Call::WriteBack)
        .count()
}

/// The place of an address in the second or the fourth range is in the same block of 0x4000 bytes.
#[test]
fn a_copy_and_a_texture_see_pixels_that_wait_through_each_range() {
    let texture = |address: u32| {
        [
            0x1E00_0001,
            0xC300_0003,
            0xC200_0000,
            0xA000_0000 | address & 0xFF_FFFF,
            0xA804_0010,
            0xB800_0303,
            DRAW,
            END,
        ]
    };
    for range in [FIRST, SECOND, THIRD, FOURTH] {
        for (offset, expected) in [(0x4000, 1), (0x8000, 0)] {
            let name = format!("{range:#x}, {offset:#x}");
            let (mut bench, recorder) = drawn();
            bench.run(&copy(range + offset, MAIN_RAM)).unwrap();
            assert_eq!(write_backs(&recorder), expected, "copy, {name}");
            let (mut bench, recorder) = drawn();
            bench.run(&texture(range + offset)).unwrap();
            assert_eq!(write_backs(&recorder), expected, "texture, {name}");
        }
    }
    let (mut bench, _) = drawn();
    // The second range shows the byte 0x4000 there.
    bench.run(&copy(SECOND + 0x6040, MAIN_RAM)).unwrap();
    assert_eq!(bench.memory.read(PhysAddr(MAIN_RAM)), Ok(Recorder::PIXEL));
}

/// No source tells which sequence they have.
#[test]
fn a_palette_vertices_indices_and_a_jump_stay_a_fault() {
    let high = 0x1004_0000;
    let cases: [(&str, Vec<u32>); 4] = [
        ("palette", vec![0xB020_0000, 0xB104_0000, 0xC400_0001]),
        ("vertices", vec![high, 0x0120_0000, DRAW]),
        ("indices", vec![0x1280_0902, high, 0x0220_0000, DRAW]),
        ("jump", vec![high, 0x0820_0000]),
    ];
    for (name, commands) in cases {
        let (mut bench, _) = drawn();
        let fault = bench.run(&[&commands[..], &[END]].concat()).unwrap_err();
        assert_eq!(fault, Fault::Unmapped(PhysAddr(SECOND)), "{name}");
    }
}

#[test]
fn the_registers_of_a_new_device_have_no_translation() {
    let mut memory = Memory::new([0; 0x1000]);
    set_width(&mut memory, 0x400);
    assert_eq!(Some(memory.width()), Width::from_register(0x200));
    GraphicsMemory::new(&memory);
    assert_eq!(memory.width(), Width::OFF);
}
