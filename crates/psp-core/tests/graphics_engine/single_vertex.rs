//! The commands `0xF0` to `0xF9` draw a shape without vertices in the memory.
//! The rules are in docs/hardware/graphics-engine.md#single-vertex.

use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::graphics_engine::renderer::{Effects, Primitive, Shape, Vertex};

const THROUGH: u32 = 0x1280_0000;
const DRAW: u32 = 0xF700_0000;
const NEXT: u32 = DRAW | 7 << 8;
const TEXTURE: u32 = 1 << 21;
const SEPARATE_COLORS: u32 = 0x5E00_0001;

type Draws = Vec<(Primitive, Vec<Vertex>)>;

fn start(primitive: u32) -> u32 {
    DRAW | primitive << 8
}

fn x(x: u32) -> u32 {
    0xF000_8000 + x * 16
}

fn float(command: u32, value: f32) -> u32 {
    command | value.to_bits() >> 8
}

fn run(commands: &[u32]) -> (Result<(), Fault>, Draws) {
    let recorder = Recorder::default();
    let mut bench = Bench::with_engine(GraphicsEngine::with_renderer(Box::new(recorder.clone())));
    let result = bench.run(&[&[BASE, THROUGH], commands, &[END]].concat());
    let draws = |call| match call {
        Call::Draw {
            shape: Shape::Screen(primitive),
            vertices,
            ..
        } => Some((primitive, vertices)),
        Call::Draw { .. } | Call::WriteBack => None,
    };
    (
        result,
        recorder.take().into_iter().filter_map(draws).collect(),
    )
}

fn last(commands: &[u32]) -> Vertex {
    let (result, draws) = run(commands);
    result.unwrap();
    draws.last().unwrap().1[0]
}

fn message(commands: &[u32]) -> String {
    run(commands).0.unwrap_err().to_string()
}

/// The high bits of X, Y, the depth and the fog have no effect.
#[test]
fn a_vertex_has_the_values_of_its_commands() {
    let commands = [
        0xF0FF_80A8,
        0xF1FF_7FF0,
        0xF2FF_1234,
        float(0xF300_0000, 0.5),
        float(0xF400_0000, 0.25),
        0xF633_2211,
        0xF8FF_FF7F,
        0xF966_5544,
        DRAW | 0x99,
    ];
    let vertex = Vertex {
        position: [10.5, -1.0, f32::from(0x1234_u16)],
        texture: [0.5, 0.25],
        color: [0x11, 0x22, 0x33, 0x99],
        effects: Effects {
            second_color: [0; 3],
            fog: 0x7F,
        },
        ..Vertex::default()
    };
    assert_eq!(last(&commands), vertex);
    // This vertex type has no through mode, so it uses the screen offset.
    let model = [0x1200_0000, 0x4C00_7000, 0x4D00_7FE0, SEPARATE_COLORS];
    let expected = Vertex {
        position: [266.5, 1.0, f32::from(0x1234_u16)],
        effects: Effects {
            second_color: [0x44, 0x55, 0x66],
            fog: 0x7F,
        },
        ..vertex
    };
    assert_eq!(last(&[&model[..], &commands].concat()), expected);
}

#[test]
fn through_mode_has_no_second_color() {
    let vertex = last(&[SEPARATE_COLORS, 0xF966_5544, DRAW]);
    assert_eq!(vertex.effects.second_color, [0; 3]);
}

/// Each command draws the part that its vertex completes. The renderer gets the other parts too, and
/// it draws nothing.
#[test]
fn the_next_vertices_make_the_shape() {
    let commands = [
        x(0),
        start(5),
        x(1),
        NEXT,
        x(2),
        NEXT,
        x(3),
        NEXT,
        x(4),
        start(0),
        x(5),
        NEXT,
    ];
    let (result, draws) = run(&commands);
    result.unwrap();
    let numbers = |(primitive, vertices): (Primitive, Vec<Vertex>)| {
        let numbers = vertices.iter().map(|vertex| vertex.position[0] as u32);
        (primitive, numbers.collect())
    };
    let draws: Vec<(Primitive, Vec<u32>)> = draws.into_iter().map(numbers).collect();
    let expected = [
        (Primitive::TriangleFan, vec![0]),
        (Primitive::TriangleFan, vec![0, 1]),
        (Primitive::TriangleFan, vec![0, 1, 2]),
        (Primitive::TriangleFan, vec![0, 2, 3]),
        (Primitive::Points, vec![4]),
        (Primitive::Points, vec![5]),
    ];
    assert_eq!(draws, expected);
}

#[test]
fn the_parts_of_a_single_vertex_are_not_a_new_state() {
    const DRAW_POINTS: u32 = 0x0400_0001;
    const NEXT_POINT: u32 = 0x0407_0001;
    let vertices = [0x0100_2000, 0x1280_0100];
    let lines = [0x0401_0001, x(1), 0xF9FF_FFFF, NEXT_POINT];
    run(&[&vertices[..], &lines].concat()).0.unwrap();
    // A complete shape can continue after each command.
    let points = [DRAW_POINTS, x(1), DRAW, NEXT_POINT];
    run(&[&vertices[..], &points].concat()).0.unwrap();
}

#[test]
fn a_different_command_in_an_incomplete_shape_is_a_fault() {
    for change in [0x5000_0001, 0x1200_0000, 0x3A00_0000, 0x0400_0001] {
        let commands = [0x0100_2000, 0x1280_0100, start(1), change, NEXT];
        let message = message(&commands);
        assert!(
            message.contains("a different state in an incomplete shape"),
            "{change:#x}: {message}"
        );
        run(&[0x0100_2000, 0x1280_0100, x(1), start(0), change, NEXT])
            .0
            .unwrap();
    }
}

#[test]
fn a_next_vertex_without_a_first_one_is_a_fault() {
    let what = "the next part of a shape that did not start";
    assert!(message(&[NEXT]).contains(what));
    assert!(message(&[0x0100_2000, 0x1280_0100, 0x0400_0001, NEXT]).contains(what));
    // All values are 0, so this vertex does not start a shape.
    assert!(message(&[x(1), DRAW, 0xF000_0000, DRAW, NEXT]).contains(what));
}

#[test]
fn unknown_switches_and_textures_are_faults() {
    for bit in 11..18 {
        let message = message(&[DRAW | 1 << bit]);
        assert!(message.contains("the switches of a single vertex"), "{bit}");
        // Only those of the first vertex have an effect.
        run(&[x(1), DRAW, NEXT | 1 << bit]).0.unwrap();
    }
    let q = float(0xF500_0000, 1.0);
    let through = message(&[q, DRAW | TEXTURE]);
    assert!(through.contains("a texture on a single vertex in through mode"));
    let far = message(&[0x1200_0000, float(0xF500_0000, 2.0), DRAW | TEXTURE]);
    assert!(far.contains("Q of a single vertex"), "{far}");
    run(&[0x1200_0000, q, DRAW | TEXTURE]).0.unwrap();
    // Clear mode does not use the texture.
    run(&[0xD300_0701, DRAW | TEXTURE]).0.unwrap();
}
