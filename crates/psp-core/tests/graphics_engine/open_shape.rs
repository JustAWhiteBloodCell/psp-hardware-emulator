//! Primitive 7 adds vertices to the last shape.
//! The rules are in docs/hardware/graphics-engine.md#next-part-of-a-shape.

use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::graphics_engine::renderer::{Primitive, Shape, Vertex};

const NEXT_PART: u32 = 7;
/// Through mode, with a position of 16 bits.
const VERTEX_TYPE: u32 = 0x1280_0100;
const MODEL_TYPE: u32 = 0x1200_0100;
const DRAW: u32 = 0x0400_0000;
const VERTEX_DATA: u32 = START + 0x1000;

fn draw(primitive: u32, count: u32) -> u32 {
    DRAW | primitive << 16 | count
}

/// The primitive and the numbers of the vertices of each draw.
type Draws = Vec<(Primitive, Vec<u8>)>;

/// Each vertex has its number as X.
fn run(commands: &[u32]) -> (Result<(), Fault>, Draws) {
    let recorder = Recorder::default();
    let mut bench = Bench::with_engine(GraphicsEngine::with_renderer(Box::new(recorder.clone())));
    for number in 0..32 {
        let at = PhysAddr(VERTEX_DATA + u32::from(number) * 6);
        bench.memory.write(at, [number]).unwrap();
    }
    let result = bench.run(&[&[BASE, 0x0100_2000, VERTEX_TYPE], commands, &[END]].concat());
    let numbers = |call| match call {
        Call::Draw {
            shape: Shape::Primitive(primitive),
            vertices,
            ..
        } => Some((primitive, vertices.iter().map(number).collect())),
        Call::Draw { .. } | Call::WriteBack => None,
    };
    (
        result,
        recorder.take().into_iter().filter_map(numbers).collect(),
    )
}

/// Only for through mode.
fn number(vertex: &Vertex) -> u8 {
    let has_number = |&number: &u8| vertex.position[0].to_bits() == f32::from(number).to_bits();
    (0..32).find(has_number).unwrap_or(u8::MAX)
}

/// The vertices of the second draw, after a first draw with this number of vertices.
fn second(primitive: u32, first: u32, count: u32) -> Vec<u8> {
    let (result, draws) = run(&[draw(primitive, first), draw(NEXT_PART, count)]);
    result.unwrap();
    assert_eq!(draws[0].0, draws[1].0, "the same primitive");
    draws[1].1.clone()
}

#[test]
fn the_next_part_starts_with_the_vertices_of_an_incomplete_shape() {
    assert_eq!(second(0, 2, 2), [2, 3], "points");
    for primitive in [1, 6] {
        assert_eq!(second(primitive, 2, 2), [2, 3]);
        assert_eq!(second(primitive, 3, 3), [2, 3, 4, 5]);
    }
    assert_eq!(second(3, 3, 3), [3, 4, 5]);
    assert_eq!(second(3, 4, 2), [3, 4, 5]);
    assert_eq!(second(3, 5, 1), [3, 4, 5]);
}

#[test]
fn the_next_part_of_a_strip_or_a_fan_has_the_same_neighbors() {
    assert_eq!(second(2, 3, 2), [2, 3, 4], "a line strip");
    assert_eq!(second(5, 1, 2), [0, 1, 2], "a fan");
    assert_eq!(second(5, 4, 2), [0, 3, 4, 5], "a fan");
    assert_eq!(second(4, 1, 3), [0, 1, 2, 3], "a triangle strip");
    assert_eq!(second(4, 4, 2), [2, 3, 4, 5], "a triangle strip");
}

/// Each second triangle of a strip has the opposite direction. A triangle without pixels at the
/// start keeps the direction of the next one.
#[test]
fn the_next_part_of_a_strip_has_the_correct_direction() {
    assert_eq!(second(4, 3, 2), [1, 1, 2, 3, 4]);
    let parts = [
        draw(4, 3),
        draw(NEXT_PART, 1),
        draw(NEXT_PART, 1),
        draw(NEXT_PART, 1),
    ];
    let (result, draws) = run(&parts);
    result.unwrap();
    let vertices: Vec<_> = draws.into_iter().map(|(_, vertices)| vertices).collect();
    assert_eq!(
        vertices,
        [
            vec![0, 1, 2],
            vec![1, 1, 2, 3],
            vec![2, 3, 4],
            vec![3, 3, 4, 5]
        ]
    );
}

#[test]
fn a_new_shape_does_not_have_the_old_vertices() {
    let (result, draws) = run(&[draw(3, 2), draw(3, 1), draw(NEXT_PART, 2)]);
    result.unwrap();
    assert_eq!(draws[2], (Primitive::Triangles, vec![2, 3, 4]));
}

/// A draw without vertices does nothing, so it does not start a shape.
#[test]
fn a_draw_without_vertices_does_not_change_the_shape() {
    let (result, draws) = run(&[draw(3, 2), draw(1, 0), draw(NEXT_PART, 1)]);
    result.unwrap();
    assert_eq!(draws[1], (Primitive::Triangles, vec![0, 1, 2]));
}

#[test]
fn a_different_type_in_through_mode_continues_the_shape() {
    let (result, draws) = run(&[draw(1, 1), 0x0100_2000, 0x1280_0180, draw(NEXT_PART, 1)]);
    result.unwrap();
    assert_eq!(draws[1].1[0], 0);
}

fn assert_fault(commands: &[u32], expected: &str) {
    let fault = run(commands).0.unwrap_err();
    assert!(
        fault.to_string().contains(expected),
        "{commands:x?}: {fault}"
    );
}

#[test]
fn a_next_part_without_a_shape_is_a_fault() {
    let what = "the next part of a shape that did not start";
    assert_fault(&[draw(NEXT_PART, 1)], what);
    let surface = [draw(1, 2), 0x0500_0404, draw(NEXT_PART, 1)];
    assert_fault(&surface, what);
}

#[test]
fn a_shape_does_not_continue_in_the_next_list() {
    let recorder = Recorder::default();
    let mut bench = Bench::with_engine(GraphicsEngine::with_renderer(Box::new(recorder)));
    bench
        .run(&[BASE, 0x0100_2000, VERTEX_TYPE, draw(1, 2), END])
        .unwrap();
    assert!(bench.run(&[draw(NEXT_PART, 1), END]).is_err());
}

/// We do not know if the GE uses the old state or the new state for the first vertices.
#[test]
fn a_different_state_in_an_incomplete_shape_is_a_fault() {
    let what = "a different state in an incomplete shape";
    for change in [0x5000_0001, MODEL_TYPE, 0x3A00_0000, 0xF700_0000] {
        assert_fault(&[draw(1, 1), change, draw(NEXT_PART, 1)], what);
    }
    assert_fault(
        &[MODEL_TYPE, draw(1, 1), 0x1200_011C, draw(NEXT_PART, 1)],
        what,
    );
}

#[test]
fn a_different_state_after_a_complete_shape_is_correct() {
    let (result, draws) = run(&[draw(1, 2), 0x5000_0001, draw(NEXT_PART, 2)]);
    result.unwrap();
    assert_eq!(draws[1], (Primitive::Lines, vec![2, 3]));
    let (result, _) = run(&[0x5000_0001, draw(1, 1), 0x5000_0001, draw(NEXT_PART, 1)]);
    result.unwrap();
}

/// The second draw has the new state, and only its vertices are in the incomplete shape.
#[test]
fn a_shape_continues_after_a_draw_with_the_new_state() {
    let next = draw(NEXT_PART, 1);
    let (result, draws) = run(&[draw(1, 2), 0x5000_0001, next, next]);
    result.unwrap();
    assert_eq!(draws[2], (Primitive::Lines, vec![2, 3]));
}
