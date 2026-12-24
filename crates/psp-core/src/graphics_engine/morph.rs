//! Mixes the morph vertices of one vertex. See docs/hardware/graphics-engine.md#morphing.

use super::renderer::Vertex;

/// There is one weight for each vertex. The first vertex gives the weights of the bones.
pub fn mix(vertices: &[Vertex], weights: &[f32]) -> Vertex {
    Vertex {
        position: sum(vertices, weights, |vertex| vertex.position),
        normal: sum(vertices, weights, |vertex| vertex.normal),
        texture: sum(vertices, weights, |vertex| vertex.texture),
        // This cast ignores the fraction, and it limits the result to 0 to 255.
        color: sum(vertices, weights, |vertex| vertex.color.map(f32::from))
            .map(|value| value as u8),
        weights: vertices[0].weights,
    }
}

fn sum<const N: usize>(
    vertices: &[Vertex],
    weights: &[f32],
    part: impl Fn(&Vertex) -> [f32; N],
) -> [f32; N] {
    let mut sum = [0.0; N];
    for (vertex, weight) in vertices.iter().zip(weights) {
        for (sum, value) in sum.iter_mut().zip(part(vertex)) {
            *sum += value * weight;
        }
    }
    sum
}
