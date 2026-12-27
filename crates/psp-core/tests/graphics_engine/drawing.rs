use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::graphics_engine::{
    Stalls,
    renderer::{Primitive, Shape, Vertex},
};

const RESET: u32 = 0x000;
const VERTICES: u32 = 0x118;
const VERTEX_DATA: u32 = START + 0x1000;
/// Uses the high bits of `BASE`.
const VERTEX_ADDRESS: u32 = 0x0100_2000;
/// Through mode, with a position of 16 bits.
const VERTEX_TYPE: u32 = 0x1280_0100;
const DRAW: u32 = 0x0400_0000;
const SIGNAL: u32 = 0x0E00_0000;
const RECTANGLES: u32 = 6 << 16;
const COLOR_BUFFER: u32 = 0x9C00_1000;
const TARGET: PhysAddr = PhysAddr(0x0400_1000);
/// A pixel has the 4 bytes that the recorder writes.
const FORMAT_8888: u32 = 0xD200_0003;

fn bench() -> (Bench, Recorder) {
    bench_with(Stalls::default())
}

fn bench_with(stalls: Stalls) -> (Bench, Recorder) {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone())).with_stalls(stalls);
    let mut bench = Bench::with_engine(engine);
    // (1, -2, 0xFFFF), (3, 4, 5), (6, 7, 8) and (9, 10, 11)
    let vertices = [
        0xFFFE_0001,
        0x0003_FFFF,
        0x0005_0004,
        0x0007_0006,
        0x0009_0008,
        0x000B_000A,
    ];
    bench.store(VERTEX_DATA, &vertices);
    bench.run(&[FORMAT_8888, END]).unwrap();
    (bench, recorder)
}

/// Runs these commands after the commands that set the vertices and the target.
fn list(commands: &[u32]) -> Vec<u32> {
    [&[BASE, VERTEX_ADDRESS, VERTEX_TYPE, COLOR_BUFFER], commands].concat()
}

fn vertex(position: [f32; 3]) -> Vertex {
    Vertex {
        position,
        ..Vertex::default()
    }
}

fn rectangle(positions: [[f32; 3]; 2]) -> Call {
    Call::Draw {
        shape: Shape::Primitive(Primitive::Rectangles),
        vertices: positions.map(vertex).to_vec(),
        target: TARGET,
    }
}

const FIRST: [[f32; 3]; 2] = [[1.0, -2.0, 65535.0], [3.0, 4.0, 5.0]];
const SECOND: [[f32; 3]; 2] = [[6.0, 7.0, 8.0], [9.0, 10.0, 11.0]];

#[test]
fn the_renderer_gets_the_vertices_and_the_state() {
    let (mut bench, recorder) = bench();
    bench.run(&list(&[DRAW | RECTANGLES | 2, END])).unwrap();
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!(recorder.take(), [rectangle(FIRST), Call::WriteBack]);
}

#[test]
fn a_draw_continues_after_the_vertices_of_the_last_one() {
    let (mut bench, recorder) = bench();
    let draw = DRAW | RECTANGLES | 2;
    bench.run(&list(&[draw, draw, END])).unwrap();
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    let calls = [rectangle(FIRST), rectangle(SECOND), Call::WriteBack];
    assert_eq!(recorder.take(), calls);
    assert_eq!(bench.read(VERTICES), VERTEX_DATA + 24);
}

#[test]
fn the_memory_has_the_pixels_at_the_end_of_a_list() {
    let (mut bench, _) = bench();
    bench.run(&list(&[DRAW | 1, END])).unwrap();
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
}

#[test]
fn the_memory_has_the_pixels_at_the_stall_address() {
    let (mut bench, recorder) = bench();
    let commands = list(&[DRAW | RECTANGLES | 2, END]);
    bench.store(START, &commands);
    bench.write(LIST, START).unwrap();
    bench.write(STALL, START + 20).unwrap();
    bench.write(RUN, 1).unwrap();
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!(recorder.take(), [rectangle(FIRST), Call::WriteBack]);

    bench.write(STALL, 0).unwrap();
    assert_eq!(recorder.take(), [], "nothing changed after the stall");
}

/// Runs the first draw, and then the list waits before these commands.
fn wait_after_a_draw(stalls: Stalls, next: &[u32]) -> (Bench, Recorder) {
    let (mut bench, recorder) = bench_with(stalls);
    let commands = [&[DRAW | RECTANGLES | 2], next].concat();
    bench.store(START, &list(&commands));
    bench.write(LIST, START).unwrap();
    bench.write(STALL, START + 20).unwrap();
    bench.write(RUN, 1).unwrap();
    (bench, recorder)
}

/// This is the known difference from the exact mode.
/// See docs/hardware/graphics-engine.md#fast-stalls
#[test]
fn with_fast_stalls_the_memory_has_old_pixels_while_a_list_waits() {
    for (stalls, pixel) in [(Stalls::Exact, Recorder::PIXEL), (Stalls::Fast, [0; 4])] {
        let (bench, _) = wait_after_a_draw(stalls, &[END]);
        assert_eq!(bench.memory.read(TARGET), Ok(pixel), "{stalls:?}");
    }
}

#[test]
fn with_fast_stalls_the_pixels_of_a_full_list_go_to_the_memory_one_time() {
    let next = [DRAW | RECTANGLES | 2, END];
    let (mut bench, recorder) = wait_after_a_draw(Stalls::Fast, &next);
    bench.write(STALL, START + 24).unwrap();
    assert_eq!(recorder.take(), [rectangle(FIRST), rectangle(SECOND)]);
    bench.write(STALL, 0).unwrap();
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
    assert_eq!(recorder.take(), [Call::WriteBack]);
}

/// Nothing reads the memory between the two lists.
#[test]
fn with_fast_stalls_a_waiting_list_keeps_the_pixels_of_the_list_before_it() {
    let (mut bench, _) = wait_after_a_draw(Stalls::Fast, &[END]);
    bench.write(STALL, 0).unwrap();
    bench.write(LIST, START).unwrap();
    bench.write(STALL, START + 20).unwrap();
    bench.write(RUN, 1).unwrap();
    assert_eq!(bench.memory.read(TARGET), Ok(Recorder::PIXEL));
}

/// A program can read the pixels after an interrupt.
#[test]
fn with_fast_stalls_an_interrupt_of_a_waiting_list_writes_the_pixels() {
    for command in [SIGNAL, FINISH] {
        let (mut bench, _) = wait_after_a_draw(Stalls::Fast, &[command, END]);
        bench.write(STALL, START + 24).unwrap();
        assert_eq!(
            bench.memory.read(TARGET),
            Ok(Recorder::PIXEL),
            "{command:#x}"
        );
    }
}

#[test]
fn with_fast_stalls_a_stop_or_a_reset_writes_the_pixels() {
    for (register, value) in [(RUN, 0), (RESET, 1)] {
        let (mut bench, _) = wait_after_a_draw(Stalls::Fast, &[END]);
        bench.write(register, value).unwrap();
        assert_eq!(
            bench.memory.read(TARGET),
            Ok(Recorder::PIXEL),
            "{register:#x}"
        );
    }
}

/// A palette, a texture and a copy can read the pixels after the stall.
#[test]
fn with_fast_stalls_the_next_commands_see_the_pixels() {
    let palette = vec![0xB000_1000, 0xB104_0000, 0xC400_0001];
    let copy = vec![
        0xB200_1000,
        0xB304_0010,
        0xB400_2000,
        0xB504_0010,
        0xEB00_0000,
        0xEC00_0000,
        0xEE00_0000,
        0xEA00_0001,
    ];
    let texture = vec![
        0x1E00_0001,
        0xC300_0003,
        0xA000_1000,
        0xA804_0010,
        0xB800_0000,
        0x1280_0102,
        DRAW | 1,
    ];
    for next in [palette, copy, texture] {
        let (mut bench, recorder) = wait_after_a_draw(Stalls::Fast, &[&next[..], &[END]].concat());
        assert_eq!(recorder.take(), [rectangle(FIRST)]);
        // The list waits again, before its end.
        bench
            .write(STALL, START + 20 + next.len() as u32 * 4)
            .unwrap();
        assert_eq!(recorder.take().first(), Some(&Call::WriteBack), "{next:x?}");
    }
}

#[test]
fn a_list_that_does_not_draw_writes_no_pixels() {
    let (mut bench, recorder) = bench();
    bench.run(&list(&[DRAW | RECTANGLES, END])).unwrap();
    assert_eq!(recorder.take(), []);
}

#[test]
fn each_number_selects_a_primitive() {
    let primitives = [
        Primitive::Points,
        Primitive::Lines,
        Primitive::LineStrip,
        Primitive::Triangles,
        Primitive::TriangleStrip,
        Primitive::TriangleFan,
        Primitive::Rectangles,
    ];
    for (number, expected) in (0..).zip(primitives) {
        let (mut bench, recorder) = bench();
        bench.run(&list(&[DRAW | number << 16 | 1, END])).unwrap();
        let calls = recorder.take();
        assert!(
            matches!(calls[0], Call::Draw { shape, .. } if shape == Shape::Primitive(expected)),
            "{number}: {calls:?}"
        );
    }
}

#[test]
fn vertices_outside_the_memory_are_a_fault() {
    let (mut bench, recorder) = bench();
    let commands = list(&[0x100F_0000, VERTEX_ADDRESS, DRAW | 1, END]);
    let fault = bench.run(&commands).unwrap_err();
    assert_eq!(fault, Fault::Unmapped(PhysAddr(0x0F00_2000)));
    assert_eq!(recorder.take(), []);
}
