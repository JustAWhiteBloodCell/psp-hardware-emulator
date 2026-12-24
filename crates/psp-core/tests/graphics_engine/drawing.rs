use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::graphics_engine::renderer::Primitive;

const VERTICES: u32 = 0x118;
const VERTEX_DATA: u32 = START + 0x1000;
/// Uses the high bits of `BASE`.
const VERTEX_ADDRESS: u32 = 0x0100_2000;
/// Through mode, with a position of 16 bits.
const VERTEX_TYPE: u32 = 0x1280_0100;
const DRAW: u32 = 0x0400_0000;
const RECTANGLES: u32 = 6 << 16;
const COLOR_BUFFER: u32 = 0x9C00_1000;
const TARGET: PhysAddr = PhysAddr(0x0400_1000);

fn bench() -> (Bench, Recorder) {
    let recorder = Recorder::default();
    let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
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
    (bench, recorder)
}

/// Runs these commands after the commands that set the vertices and the target.
fn list(commands: &[u32]) -> Vec<u32> {
    [&[BASE, VERTEX_ADDRESS, VERTEX_TYPE, COLOR_BUFFER], commands].concat()
}

fn rectangle(positions: [[f32; 3]; 2]) -> Call {
    Call::Draw {
        primitive: Primitive::Rectangles,
        positions: positions.to_vec(),
        target: TARGET,
    }
}

const FIRST: [[f32; 3]; 2] = [[1.0, -2.0, 65535.0], [3.0, 4.0, 5.0]];
const SECOND: [[f32; 3]; 2] = [[6.0, 7.0, 8.0], [9.0, 10.0, 11.0]];

#[test]
fn the_renderer_gets_the_vertices_and_the_state() {
    let (mut bench, recorder) = bench();
    bench.run(&list(&[DRAW | RECTANGLES | 2, END])).unwrap();
    assert_eq!(recorder.take(), [rectangle(FIRST), Call::WriteBack]);
}

#[test]
fn a_draw_continues_after_the_vertices_of_the_last_one() {
    let (mut bench, recorder) = bench();
    let draw = DRAW | RECTANGLES | 2;
    bench.run(&list(&[draw, draw, END])).unwrap();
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
    assert_eq!(recorder.take(), [rectangle(FIRST), Call::WriteBack]);

    bench.write(STALL, 0).unwrap();
    assert_eq!(recorder.take(), [], "nothing changed after the stall");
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
            matches!(calls[0], Call::Draw { primitive, .. } if primitive == expected),
            "{number}: {calls:?}"
        );
    }
}

#[test]
fn a_draw_that_we_do_not_emulate_is_a_fault() {
    let cases = [
        (VERTEX_TYPE, DRAW | 7 << 16 | 1, "primitive"),
        (0x1200_0100, DRAW | 1, "vertex type"),
        (0x1280_0000, DRAW | 1, "vertex type"),
        (0x1280_0180, DRAW | 1, "vertex type"),
        (0x1280_011C, DRAW | 1, "vertex type"),
        (0x1280_0900, DRAW | 1, "vertex type"),
    ];
    for (vertex_type, draw, expected) in cases {
        let (mut bench, recorder) = bench();
        let fault = bench.run(&list(&[vertex_type, draw, END])).unwrap_err();
        assert!(fault.to_string().contains(expected), "{draw:#x}: {fault}");
        assert_eq!(recorder.take(), []);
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

#[test]
fn vertices_that_are_not_aligned_are_a_fault() {
    let (mut bench, _) = bench();
    let commands = list(&[VERTEX_ADDRESS | 1, DRAW | 1, END]);
    let fault = bench.run(&commands).unwrap_err();
    assert_eq!(fault, Fault::Unaligned(PhysAddr(VERTEX_DATA + 1)));
}
