use crate::{
    commands::{Commands, VIEWPORT_CENTER, VIEWPORT_SCALE},
    geometry::*,
};

const DEPTH_CLAMP: u32 = 0x1C;
const FOG: u32 = 0x1F;

/// W of the vertices is 64, so X and Y are the pixels.
fn commands() -> Commands {
    Commands::new()
        .floats(VIEWPORT_SCALE, &[64.0, 64.0, 64.0])
        .floats(VIEWPORT_CENTER, &[0.0, 0.0, 0.0])
}

fn vertex([x, y]: [f32; 2], fog: f32) -> ClipVertex {
    ClipVertex {
        position: [x, y, 1.0, 64.0],
        texture: [x, y, 1.0],
        color: [fog; 4],
        fog,
        ..ClipVertex::default()
    }
}

fn places(vertices: &[Flat]) -> Vec<[f32; 2]> {
    let vertices = vertices.iter();
    vertices.map(|v| [v.position[0], v.position[1]]).collect()
}

#[test]
fn a_rectangle_contains_a_center_to_the_left_of_it() {
    let step = 1.0 / 16.0;
    let engine = commands().run();
    for (first, second, expected) in [
        ([2.0, 3.0], [8.0, 9.0], [[2.0 - step, 3.0], [8.0, 9.0]]),
        ([8.0, 9.0], [2.0, 3.0], [[8.0, 9.0], [2.0 - step, 3.0]]),
        // From the bottom left to the top right, the rule is also for the top.
        (
            [2.0, 9.0],
            [8.0, 3.0],
            [[2.0 - step, 9.0], [8.0, 3.0 - step]],
        ),
        ([8.0, 3.0], [2.0, 9.0], [[8.0, 3.0], [2.0 - step, 9.0]]),
    ] {
        let corners = [vertex(first, 255.0), vertex(second, 255.0)];
        assert_eq!(places(&rectangle(&corners, engine.state())), expected);
    }
}

/// The half with the first vertex has the fog of the second one.
#[test]
fn each_half_of_a_rectangle_has_one_level_of_fog() {
    let engine = commands().number(FOG, 1).run();
    let corners = [vertex([2.0, 3.0], 10.0), vertex([8.0, 9.0], 20.0)];
    let halves = rectangle(&corners, engine.state());
    let step = 1.0 / 16.0;
    assert_eq!(
        places(&halves),
        [[2.0 - step, 3.0], [5.0, 9.0], [5.0, 3.0], [8.0, 9.0]]
    );
    assert_eq!(
        halves.iter().map(|v| v.fog).collect::<Vec<f32>>(),
        [20.0, 20.0, 10.0, 10.0]
    );
    assert_eq!(
        halves.iter().map(|v| v.color).collect::<Vec<_>>(),
        [[20.0; 4]; 4]
    );
}

/// S is from the vertex with the same X, and Q also. T is from the vertex with the same Y.
#[test]
fn a_rectangle_mixes_the_texture_coordinates_of_its_vertices() {
    let engine = commands().run();
    let mut corners = [vertex([0.0, 0.0], 255.0), vertex([16.0, 16.0], 255.0)];
    corners[0].texture = [64.0, 128.0, 64.0];
    corners[1].texture = [192.0, 256.0, 128.0];
    let [first, second] = rectangle(&corners, engine.state())[..] else {
        panic!("this is not one rectangle");
    };
    // The left side is 1/256 of the width before the first vertex.
    let part = 1.0 / 256.0;
    assert_eq!(first.texture, [1.0 - 2.0 * part, 2.0, 1.0 - part]);
    assert_eq!(second.texture, [3.0, 4.0, 2.0]);
}

/// The clamp of the depth does not remove this rule, because the GE does not clip these shapes.
#[test]
fn points_and_rectangles_need_all_vertices_on_the_screen() {
    for clamp in [0, 1] {
        let engine = commands().number(DEPTH_CLAMP, clamp).run();
        let mut far = vertex([-1.0, 3.0], 255.0);
        far.position[2] = -65.0;
        assert_eq!(point(&far, engine.state()), []);
        let corners = [vertex([2.0, 3.0], 255.0), far];
        assert_eq!(rectangle(&corners, engine.state()), []);
    }
}

#[test]
fn the_near_plane_cuts_a_line() {
    let engine = commands().number(DEPTH_CLAMP, 1).run();
    let start = vertex([0.0, 0.0], 0.0);
    let mut end = vertex([16.0, 32.0], 255.0);
    let (mut inside, mut outside) = (start, end);
    inside.position[2] = 0.0;
    outside.position[2] = -128.0;
    let ends = line(&[inside, outside], engine.state());
    assert_eq!(places(&ends), [[0.0, 0.0], [8.0, 16.0]]);
    let ends = line(&[outside, inside], engine.state());
    assert_eq!(places(&ends), [[8.0, 16.0], [0.0, 0.0]]);
    // Without smooth shading, the last vertex gives the color.
    assert_eq!(ends[0].color, [0.0; 4]);
    // The clamp is off.
    end.position[2] = -128.0;
    assert_eq!(line(&[start, end], commands().run().state()), []);
}
