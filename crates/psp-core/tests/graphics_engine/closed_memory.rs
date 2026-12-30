//! The pixels stay in the renderer until a different part needs them.
//! See docs/design.md#closed-graphics-memory

use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::{
    bus::Bus,
    graphics_engine::{
        Stalls,
        renderer::{Draw, Renderer},
        state::State,
    },
    saved_state::StateFile,
    scanout::Framebuffer,
    screen::PixelFormat,
};
use std::ops::Range;

const DRAW: u32 = 0x0400_0001;
/// A color buffer of 480 x 272 pixels in the graphics memory, and vertices in the main RAM.
const SETTINGS: [u32; 9] = [
    BASE,
    0x0100_2000,
    // Through mode, with a position of 16 bits.
    0x1280_0100,
    0x9C00_1000,
    0x9D04_0200,
    0x9E10_0000,
    0x9F04_0200,
    0xD200_0003,
    0xD500_0000 | 271 << 10 | 479,
];
const TARGET: PhysAddr = PhysAddr(0x0400_1000);
const REGISTERS: u32 = 0x1D40_0000;

fn bench() -> (Bench, Recorder) {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
    (Bench::with_engine(engine), recorder)
}

/// The number of write-backs after the last call.
fn write_backs(recorder: &Recorder) -> usize {
    let calls = recorder.take();
    calls
        .iter()
        .filter(|&call| *call == Call::WriteBack)
        .count()
}

/// Runs the commands, with a stall after each one from the first draw. Nobody reads the memory.
fn run_with_stalls(bench: &mut Bench, settings: &[u32], commands: &[u32]) {
    let list = [&SETTINGS, settings, commands, &[END]].concat();
    bench.store(START, &list);
    bench.write(LIST, START).unwrap();
    let first = START + (SETTINGS.len() + settings.len()) as u32 * 4;
    bench.write(STALL, first).unwrap();
    bench.write(RUN, 1).unwrap();
    for number in 1..=commands.len() as u32 + 1 {
        bench.write(STALL, first + number * 4).unwrap();
    }
}

#[test]
fn a_stall_without_a_reader_writes_no_pixels() {
    let (mut bench, recorder) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW; 5]);
    run_with_stalls(&mut bench, &[], &[DRAW; 5]);
    assert_eq!(write_backs(&recorder), 0);
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!((write_backs(&recorder), bench.memory.openings()), (1, 1));
}

/// The CPU writes a byte between two draws. The pixels come first, and the second draw sees the byte.
#[test]
fn the_next_draw_sees_a_write_of_the_cpu() {
    let (mut bench, recorder) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    bench.memory.write(TARGET, [9]).unwrap();
    assert_eq!(write_backs(&recorder), 1);
    assert_eq!(bench.memory.read(TARGET), Ok([9, 2, 3, 4]));
    let copy = [
        0xB200_1000,
        0xB304_0010,
        0xB400_0000,
        0xB508_0010,
        0xEB00_0000,
        0xEC00_0000,
        0xEE00_0000,
        0xEA00_0001,
    ];
    run_with_stalls(&mut bench, &[], &copy);
    assert_eq!(bench.memory.read(PhysAddr(0x0800_0000)), Ok([9, 2, 3, 4]));
}

/// The draw of an earlier list changed these addresses. Before, the memory always had its pixels.
#[test]
fn the_engine_reads_new_pixels_as_vertices_indices_and_commands() {
    let in_buffer = [0x1004_0000, 0x0100_1000];
    let cases = [
        ("vertices", [&in_buffer[..], &[DRAW]].concat(), 1),
        (
            "indices",
            vec![0x1280_0900, 0x1004_0000, 0x0200_1000, DRAW],
            1,
        ),
        ("a jump", vec![0x1004_0000, 0x0800_1004], 1),
        (
            "vertices before the buffer",
            vec![0x1004_0000, 0x0100_0FF0, DRAW],
            0,
        ),
        ("vertices in the main RAM", vec![DRAW], 0),
    ];
    for (name, commands, expected) in cases {
        let (mut bench, recorder) = bench();
        // The jump continues after the pixel, and the list ends there.
        bench.store(TARGET.0 + 4, &[END]);
        run_with_stalls(&mut bench, &[], &[DRAW]);
        assert_eq!(write_backs(&recorder), 0, "{name}");
        let list = [&SETTINGS, &commands[..], &[END]].concat();
        bench.store(START, &list);
        bench.write(LIST, START).unwrap();
        bench.write(STALL, 0).unwrap();
        bench.write(RUN, 1).unwrap();
        assert_eq!(write_backs(&recorder), expected, "{name}");
    }
}

#[test]
fn a_fault_in_a_list_keeps_the_earlier_pixels() {
    let (mut bench, _) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    assert!(bench.run(&[0x100F_0000, 0x0100_2000, DRAW]).is_err());
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
}

/// The state of a closed memory is that of an open one.
#[test]
fn a_saved_state_has_the_pixels() {
    let save = |reads_first: bool, writes_back: bool| {
        let (mut bench, _) = bench();
        run_with_stalls(&mut bench, &[], &[DRAW]);
        let mut bus = Bus::new(bench.memory);
        bus.attach(PhysAddr(REGISTERS), 0x1000, Box::new(bench.engine));
        if reads_first {
            assert_eq!(bus.memory.read(TARGET), Ok(Recorder::PIXEL));
        }
        if writes_back {
            bus.write_back().unwrap();
        }
        let mut file = StateFile::save();
        bus.state(&mut file).unwrap();
        file.into_bytes().unwrap()
    };
    let open = save(true, true);
    assert_eq!(save(false, true), open);
    assert_eq!(save(false, false), open);
    assert_eq!(save(true, false), open);
}

const DEPTH_TEST_ON: u32 = 0x2300_0001;
const SECOND_TARGET: PhysAddr = PhysAddr(0x0410_0000);
/// A color buffer with 16 bits at the second address.
const SECOND: [u32; 2] = [0x9C10_0000, 0xD200_0000];
/// From the first pixel to the last one: 271 lines with 512 pixels, and 480 pixels.
const PIXELS: u64 = 271 * 512 + 480;

fn area(start: PhysAddr, size: u64) -> Range<u64> {
    let start = u64::from(start.0);
    start..start + size
}

#[test]
fn a_reader_of_one_buffer_does_not_open_the_other_one() {
    let (mut bench, recorder) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    run_with_stalls(&mut bench, &SECOND, &[DRAW]);
    assert_eq!(bench.memory.read(SECOND_TARGET), Ok(Recorder::PIXEL));
    assert_eq!(recorder.take_written(), [area(SECOND_TARGET, PIXELS * 2)]);
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!(recorder.take_written(), [area(TARGET, PIXELS * 4)]);
    assert_eq!(bench.memory.openings(), 2);
}

/// The first byte after a buffer, and a different buffer, are open for the CPU.
#[test]
fn a_write_beside_the_buffers_stays_for_the_next_list() {
    let (mut bench, recorder) = bench();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    let after = PhysAddr(TARGET.0 + PIXELS as u32 * 4);
    bench.memory.write(after, [5]).unwrap();
    run_with_stalls(&mut bench, &[], &[DRAW]);
    assert_eq!(bench.memory.read(after), Ok([5]));
    assert_eq!(recorder.take_written(), []);
}

/// The renderer also keeps the depths that a draw only compares. A write must open them, or the next
/// draw compares old depths.
#[test]
fn a_write_to_depths_that_a_draw_only_compares_opens_them() {
    let (mut bench, recorder) = bench();
    let only_compare = [DEPTH_TEST_ON, 0xE700_0001];
    run_with_stalls(&mut bench, &only_compare, &[DRAW]);
    bench.memory.write(SECOND_TARGET, [5]).unwrap();
    assert_eq!(recorder.take_written(), [area(SECOND_TARGET, PIXELS * 2)]);
}

/// Two buffers with a common byte have a sequence, so the renderer writes the two.
#[test]
fn buffers_with_a_common_byte_open_together() {
    let (mut bench, recorder) = bench();
    // The depths start at the last pixel of the colors.
    let end = 0x1000 + (PIXELS as u32 - 4) * 4;
    let depths = [DEPTH_TEST_ON, 0x9E00_0000 | end];
    run_with_stalls(&mut bench, &depths, &[DRAW]);
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    let size = u64::from(end - 0x1000) + PIXELS * 2;
    assert_eq!(recorder.take_written(), [area(TARGET, size)]);
}

/// With 128 pixels in each line, the pixels after the stride are in the 3 lines after the last one.
#[test]
fn a_wide_drawing_area_has_more_lines() {
    let last = 0x1000 + (272 + 3) * 128 * 4 - 1;
    for (offset, expected) in [(last, 1), (last + 1, 0)] {
        let (mut bench, recorder) = bench();
        run_with_stalls(&mut bench, &[0x9D04_0080], &[DRAW]);
        bench
            .memory
            .read::<1>(PhysAddr(0x0400_0000 + offset))
            .unwrap();
        assert_eq!(write_backs(&recorder), expected, "{offset:#x}");
    }
}

/// A copy of lines with 16 pixels of 32 bits. The stride is also 16.
fn copy(source: u32, destination: u32, lines: u32) -> [u32; 8] {
    let high = |command: u32, at: u32| command << 24 | (at >> 24) << 16 | 0x10;
    [
        0xB200_0000 | source & 0xFF_FFFF,
        high(0xB3, source),
        0xB400_0000 | destination & 0xFF_FFFF,
        high(0xB5, destination),
        0xEB00_0000,
        0xEC00_0000,
        0xEE00_000F | (lines - 1) << 10,
        0xEA00_0001,
    ]
}

#[test]
fn a_copy_opens_only_its_two_areas() {
    let main = 0x0810_0000;
    let (first, second) = (TARGET.0, SECOND_TARGET.0);
    let areas = [area(TARGET, PIXELS * 4), area(SECOND_TARGET, PIXELS * 2)];
    let cases = [
        ("no buffer", main, main + 0x100, 1, vec![]),
        ("64 bytes before", first - 64, main, 1, vec![]),
        ("a second line", first - 64, main, 2, vec![0]),
        ("a line across the start", first - 48, main, 1, vec![0]),
        ("from the first", first, main, 1, vec![0]),
        ("to the second", main, second, 1, vec![1]),
        ("from one to the other", second, first, 1, vec![1, 0]),
    ];
    for (name, source, destination, lines, expected) in cases {
        let (mut bench, recorder) = bench();
        run_with_stalls(&mut bench, &[], &[DRAW]);
        run_with_stalls(&mut bench, &SECOND, &[DRAW]);
        run_with_stalls(&mut bench, &[], &copy(source, destination, lines));
        let expected: Vec<_> = expected
            .into_iter()
            .map(|at: usize| areas[at].clone())
            .collect();
        assert_eq!(recorder.take_written(), expected, "{name}");
    }
}

const PICTURE: Framebuffer = Framebuffer {
    address: TARGET,
    stride: 512,
    format: PixelFormat::Rgba8888,
};

/// The renderer compares the buffers, so the engine gives it also a different format.
#[test]
fn the_engine_asks_the_renderer_only_for_a_complete_picture() {
    let after = PhysAddr(TARGET.0 + 4);
    let half = PixelFormat::Rgb565;
    let at = |address| Framebuffer { address, ..PICTURE };
    let cases = [
        ("the buffer", PICTURE, true),
        (
            "a different format",
            Framebuffer {
                format: half,
                ..PICTURE
            },
            true,
        ),
        ("one pixel after the buffer", at(after), false),
        ("a different buffer", at(SECOND_TARGET), false),
        ("the main RAM", at(PhysAddr(0x0800_0000)), false),
    ];
    for (name, picture, expected) in cases {
        let (mut bench, recorder) = bench();
        run_with_stalls(&mut bench, &[], &[DRAW]);
        assert_eq!(bench.memory.show(&picture), Ok(expected), "{name}");
        let shown = expected.then_some(picture);
        assert_eq!(recorder.take_shown(), Vec::from_iter(shown), "{name}");
        assert_eq!(bench.memory.openings(), 0, "{name}");
    }
}

/// The renderer does not have the pixels of the CPU.
#[test]
fn an_access_of_the_cpu_ends_the_way_without_the_memory() {
    let accesses: [fn(&mut Memory); 2] = [
        |memory| memory.write(TARGET, [9]).unwrap(),
        |memory| assert!(memory.read::<1>(TARGET).is_ok()),
    ];
    for access in accesses {
        let (mut bench, _) = bench();
        assert_eq!(bench.memory.show(&PICTURE), Ok(false), "before a draw");
        run_with_stalls(&mut bench, &[], &[DRAW]);
        access(&mut bench.memory);
        assert_eq!(bench.memory.show(&PICTURE), Ok(false));
        run_with_stalls(&mut bench, &[], &[DRAW]);
        assert_eq!(bench.memory.show(&PICTURE), Ok(true));
    }
}

/// With fast stalls, the CPU can change the open memory while the list waits. The renderer does not
/// see this, so the picture must come from the memory.
#[test]
fn with_fast_stalls_the_picture_of_a_waiting_list_comes_from_the_memory() {
    for (stalls, expected) in [(Stalls::Exact, true), (Stalls::Fast, false)] {
        let recorder = Recorder::default();
        let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
        let mut bench = Bench::with_engine(engine.with_stalls(stalls));
        let list = [&SETTINGS[..], &[DRAW, END]].concat();
        bench.store(START, &list);
        bench.write(LIST, START).unwrap();
        // The list waits after the draw.
        bench
            .write(STALL, START + (list.len() as u32 - 1) * 4)
            .unwrap();
        bench.write(RUN, 1).unwrap();
        assert!(matches!(recorder.take()[..], [Call::Draw { .. }]));
        assert_eq!(bench.memory.show(&PICTURE), Ok(expected), "{stalls:?}");
    }
}

/// The pixels are lost, and the memory has old ones.
struct NoAnswer;

impl Renderer for NoAnswer {
    fn draw(&mut self, _: &Draw<'_>, _: &State, _: &mut Memory) -> Result<(), Fault> {
        Ok(())
    }

    fn write_back(&mut self, _: &Range<u64>, _: &mut Memory) -> Result<(), Fault> {
        Err(Fault::Renderer)
    }

    fn show(&mut self, _: &Framebuffer) -> Result<bool, Fault> {
        Ok(true)
    }
}

#[test]
fn nothing_uses_the_old_pixels_after_a_write_back_that_failed() {
    let mut bench = Bench::with_engine(GraphicsEngine::with_renderer(Box::new(NoAnswer)));
    run_with_stalls(&mut bench, &[], &[DRAW]);
    for _ in 0..3 {
        let result = bench.engine.write_back(&mut bench.memory);
        assert_eq!(result, Err(Fault::Renderer));
    }
    let list = [&SETTINGS[..], &[DRAW, END]].concat();
    assert_eq!(bench.run(&list), Err(Fault::Renderer));
}
