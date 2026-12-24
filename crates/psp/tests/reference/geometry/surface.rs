//! See docs/hardware/graphics-engine.md#curved-surfaces

use super::{
    Vertex, bones,
    curve::{Sample, curve},
    texture::ENVIRONMENT,
    vector::{add_scaled, cross, normalize},
};
use psp_core::graphics_engine::{
    renderer::{Surface, SurfaceKind},
    state::State,
};

/// The control points after the bones.
struct Points<'a> {
    vertices: Vec<Vertex>,
    /// The number of points along U.
    row: usize,
    state: &'a State,
}

/// Changes the control points of a surface into triangles. The bones are already applied, so
/// use `transform_after_bones` for the result.
pub fn surface_triangles(surface: &Surface, points: &[Vertex], state: &State) -> Vec<[Vertex; 3]> {
    let (u_count, v_count) = surface.points;
    let (u_edges, v_edges) = match surface.kind {
        SurfaceKind::Bezier => (0, 0),
        SurfaceKind::Spline { edges } => edges,
    };
    let (u_divisions, v_divisions) = state.patch().divisions;
    let points = Points {
        vertices: points.iter().map(|v| bones::apply(v, state)).collect(),
        row: u_count as usize,
        state,
    };
    let v_parts = curve(surface.kind, v_count, v_edges, v_divisions);
    let mut triangles = Vec::new();
    for u_part in curve(surface.kind, u_count, u_edges, u_divisions) {
        for v_part in &v_parts {
            triangles.extend(points.triangles(&u_part, v_part));
        }
    }
    triangles
}

impl Points<'_> {
    fn triangles(&self, u_line: &[Sample], v_line: &[Sample]) -> Vec<[Vertex; 3]> {
        let row = |v| u_line.iter().map(|u| self.vertex(u, v)).collect();
        let rows: Vec<Vec<Vertex>> = v_line.iter().map(row).collect();
        let mut triangles = Vec::new();
        for rows in rows.windows(2) {
            for (top, below) in rows[0].windows(2).zip(rows[1].windows(2)) {
                triangles.push([top[0], below[0], top[1]]);
                triangles.push([top[1], below[0], below[1]]);
            }
        }
        triangles
    }

    fn vertex(&self, u: &Sample, v: &Sample) -> Vertex {
        let kind = self.state.vertex_type();
        let sum = |u_weights, v_weights| Sum {
            points: self,
            start: v.first * self.row + u.first,
            u_weights,
            v_weights,
        };
        let on_surface = sum(u.weights, v.weights);
        let has_normal = kind.normal != 0
            || self.state.is_lighting_on()
            || self.state.texture_mapping().mode == ENVIRONMENT;
        Vertex {
            position: on_surface.of(|point| point.position),
            normal: if has_normal {
                let along_u = sum(u.slopes, v.weights).of(|point| point.position);
                let along_v = sum(u.weights, v.slopes).of(|point| point.position);
                self.normal(along_u, along_v)
            } else {
                [0.0, 0.0, 1.0]
            },
            texture: if kind.texture == 0 {
                [u.coordinate, v.coordinate]
            } else {
                on_surface.of(|point| point.texture)
            },
            color: if kind.color == 0 {
                self.vertices[0].color
            } else {
                let color = on_surface.of(|point| point.color.map(f32::from));
                // This cast limits the result to 0 to 255.
                color.map(|value| value.round() as u8)
            },
            weights: [0.0; 8],
        }
    }

    fn normal(&self, along_u: [f32; 3], along_v: [f32; 3]) -> [f32; 3] {
        let normal = normalize(cross(along_u, along_v)).0;
        if self.state.patch().front_face == 1 {
            normal.map(|value| -value)
        } else {
            normal
        }
    }
}

/// The sum of 4 x 4 control points with their weights.
struct Sum<'a> {
    points: &'a Points<'a>,
    /// The index of the first point.
    start: usize,
    u_weights: [f32; 4],
    v_weights: [f32; 4],
}

impl Sum<'_> {
    fn of<const N: usize>(&self, part: impl Fn(&Vertex) -> [f32; N]) -> [f32; N] {
        let mut sum = [0.0; N];
        for (row, v_weight) in self.v_weights.iter().enumerate() {
            for (column, u_weight) in self.u_weights.iter().enumerate() {
                let point = &self.points.vertices[self.start + row * self.points.row + column];
                sum = add_scaled(sum, part(point), u_weight * v_weight);
            }
        }
        sum
    }
}
