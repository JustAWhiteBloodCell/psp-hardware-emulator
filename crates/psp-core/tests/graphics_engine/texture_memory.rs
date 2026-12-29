//! See docs/hardware/graphics-memory.md#second-range and
//! docs/hardware/graphics-engine.md#texture-without-memory.

use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::graphics_engine::texture_memory;

const SECOND: u32 = 0x0420_0000;
const FIRST: u32 = 0x0400_0000;
/// The end of the fourth range.
const LAST_END: u32 = 0x0480_0000;

/// Each 256 bytes have their number.
fn memory() -> Memory {
    let mut memory = Memory::new([0; 0x1000]);
    let bytes = memory.slice_mut(PhysAddr(FIRST), 0x20_0000).unwrap();
    for (number, part) in bytes.as_chunks_mut::<256>().0.iter_mut().enumerate() {
        part.fill(number as u8);
    }
    memory
}

#[test]
fn the_memory_is_the_same_before_its_end() {
    let memory = memory();
    let bytes = texture_memory::read(&memory, PhysAddr(SECOND - 512), 512).unwrap();
    assert_eq!(*bytes, [[0xFE; 256], [0xFF; 256]].concat());
}

#[test]
fn the_second_range_has_two_changed_address_bits() {
    let memory = memory();
    let bytes = texture_memory::read(&memory, PhysAddr(SECOND - 256), 256 * 9).unwrap();
    let numbers: Vec<u8> = bytes.iter().step_by(256).copied().collect();
    assert_eq!(numbers, [0xFF, 6, 7, 4, 5, 2, 3, 0, 1]);
}

#[test]
fn a_texture_that_leaves_its_memory_is_a_fault() {
    let memory = memory();
    for (at, size) in [
        (LAST_END - 16, 17),
        (0x0A00_0000 - 16, 32),
        (0x0001_4000 - 16, 32),
    ] {
        let fault = Fault::Unmapped(PhysAddr(at));
        let result = texture_memory::read(&memory, PhysAddr(at), size);
        assert_eq!(result.unwrap_err(), fault, "{at:#x}");
    }
}

#[test]
fn a_texture_without_memory_has_texels_of_0() {
    let memory = memory();
    for at in [0, 0x03FF_FFF0, LAST_END, 0x0A00_0000, 0x0FFF_FFF0] {
        let bytes = texture_memory::read(&memory, PhysAddr(at), 48).unwrap();
        assert_eq!(*bytes, [0; 48], "{at:#x}");
    }
}

/// Draws one point with these commands, and gives the warnings.
fn warnings(commands: &[u32]) -> Vec<String> {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    let mut bench = Bench::with_engine(engine);
    // Through mode, with texture coordinates and positions of 16 bits.
    let vertex = [BASE, 0x0100_2000, 0x1280_0102];
    let list = [&vertex[..], commands, &[0x0400_0001, END]].concat();
    bench.run(&list).unwrap();
    let calls = recorder.take();
    assert!(matches!(calls[..], [Call::Draw { .. }]), "{calls:?}");
    let warnings = bench.engine.warnings();
    warnings.iter().map(ToString::to_string).collect()
}

const TEXTURE_ON: u32 = 0x1E00_0001;
/// Level 0 is in the main RAM.
const LEVEL_0: [u32; 2] = [0xA000_8000, 0xA808_0010];
/// Level 1 is after the main RAM.
const LEVEL_1: [u32; 2] = [0xA100_0010, 0xA90A_0010];
const TWO_LEVELS: u32 = 0xC201_0000;
const USES_LEVELS: u32 = 0xC600_0004;

#[test]
fn a_draw_with_a_texture_without_memory_gives_a_warning() {
    let text = |at| format!("graphics engine: used texels of 0 without memory at {at}");
    assert_eq!(warnings(&[TEXTURE_ON]), [text("0x0")]);
    let levels = [&LEVEL_0[..], &LEVEL_1, &[TEXTURE_ON, TWO_LEVELS]].concat();
    let commands = [&levels[..], &[USES_LEVELS]].concat();
    assert_eq!(warnings(&commands), [text("0xa000010")]);
}

#[test]
fn a_texture_that_the_draw_does_not_read_gives_no_warning() {
    let levels = [&LEVEL_0[..], &LEVEL_1, &[TEXTURE_ON, TWO_LEVELS]].concat();
    let cases: [(&str, &[u32]); 4] = [
        ("off", &[]),
        ("clear mode", &[TEXTURE_ON, 0xD300_0101]),
        ("in the memory", &[LEVEL_0[0], LEVEL_0[1], TEXTURE_ON]),
        ("a level that the filter does not use", &levels),
    ];
    for (name, commands) in cases {
        assert_eq!(warnings(commands), [""; 0], "{name}");
    }
}
