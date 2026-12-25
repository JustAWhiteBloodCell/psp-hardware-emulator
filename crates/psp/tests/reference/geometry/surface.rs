//! See docs/hardware/graphics-engine.md#curved-surfaces

use super::{
    Vertex, bones,
    curve::{Sample, curve, mix_line, mix_number},
    texture::ENVIRONMENT,
    vector::{cross, normalize},
};
use psp_core::graphics_engine::{
    renderer::{Effects, Surface, SurfaceKind},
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
    let parts = parts(surface, points, state);
    let divisions = parts.iter().flat_map(|rows| divisions(rows));
    divisions
        .flat_map(|(_, [[start, right], [below, end]])| {
            [[start, below, right], [right, below, end]]
        })
        .collect()
}

/// Each division has the left side and the diagonal. The last one of a patch also has the right side.
pub fn surface_lines(surface: &Surface, points: &[Vertex], state: &State) -> Vec<[Vertex; 2]> {
    let patch = state.patch().divisions.0.max(1) as usize;
    let mut lines = Vec::new();
    for rows in parts(surface, points, state) {
        for (u, [[start, right], [below, end]]) in divisions(&rows) {
            lines.extend([[start, below], [below, right]]);
            if (u + 1) % patch == 0 {
                lines.push([right, end]);
            }
        }
    }
    lines
}

pub fn surface_points(surface: &Surface, points: &[Vertex], state: &State) -> Vec<Vertex> {
    parts(surface, points, state).concat().concat()
}

/// The number along U and the corners of each division: two on the first line, and two below.
fn divisions(rows: &[Vec<Vertex>]) -> Vec<(usize, [[Vertex; 2]; 2])> {
    let lines = rows.array_windows();
    let divisions = lines.flat_map(|[top, below]| {
        let sides = top.array_windows().zip(below.array_windows());
        sides.map(|(&top, &below)| [top, below]).enumerate()
    });
    divisions.collect()
}

/// The rows of vertices of each part.
fn parts(surface: &Surface, points: &[Vertex], state: &State) -> Vec<Vec<Vec<Vertex>>> {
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
    let mut parts = Vec::new();
    for u_part in curve(surface.kind, u_count, u_edges, u_divisions) {
        for v_part in &v_parts {
            let row = |v| u_part.iter().map(|u| points.vertex(u, v)).collect();
            parts.push(v_part.iter().map(row).collect());
        }
    }
    parts
}

impl Points<'_> {
    fn vertex(&self, u: &Sample, v: &Sample) -> Vertex {
        let kind = self.state.vertex_type();
        let has_normal = kind.normal != 0
            || self.state.is_lighting_on()
            || self.state.texture_mapping().mode == ENVIRONMENT;
        let (position, along_u, along_v) = self.numbers(u, v, |point| point.position);
        Vertex {
            position,
            normal: if has_normal {
                self.normal(along_u, along_v)
            } else {
                [0.0, 0.0, 1.0]
            },
            texture: if kind.texture == 0 {
                [u.coordinate, v.coordinate]
            } else {
                self.numbers(u, v, |point| point.texture).0
            },
            color: if kind.color == 0 {
                self.vertices[0].color
            } else {
                self.color(u, v)
            },
            weights: [0.0; 8],
            effects: Effects::NONE,
        }
    }

    /// The four lines of control points along V. Each one has a different U.
    fn columns<T>(&self, u: &Sample, v: &Sample, part: impl Fn(&Vertex) -> T) -> [[T; 4]; 4] {
        let start = v.first * self.row + u.first;
        std::array::from_fn(|column| {
            std::array::from_fn(|row| part(&self.vertices[start + row * self.row + column]))
        })
    }

    /// The point on the surface, and its directions along U and V. The GE mixes along V first.
    fn numbers<const N: usize>(
        &self,
        u: &Sample,
        v: &Sample,
        part: impl Fn(&Vertex) -> [f32; N],
    ) -> ([f32; N], [f32; N], [f32; N]) {
        let mix = |a: [f32; N], b: [f32; N], part| {
            std::array::from_fn(|lane| mix_number(a[lane], b[lane], part))
        };
        let subtract = |a: [f32; N], b: [f32; N]| std::array::from_fn(|lane| b[lane] - a[lane]);
        let columns = self.columns(u, v, part);
        let columns = columns.map(|points| mix_line(points, &v.parts, mix, |a, b| [a, b]));
        let (position, along_u) = mix_line(columns.map(|(at, _)| at), &u.parts, mix, subtract);
        let ends = [0, 1].map(|end| {
            let points = columns.map(|(_, ends)| ends[end]);
            mix_line(points, &u.parts, mix, |_, _| ()).0
        });
        (position, along_u, subtract(ends[0], ends[1]))
    }

    /// A color has 7 more bits between two points, and they start as 1.
    fn color(&self, u: &Sample, v: &Sample) -> [u8; 4] {
        let mix = |a: [i32; 4], b: [i32; 4], part: i32| {
            std::array::from_fn(|lane| a[lane] + (((b[lane] - a[lane]) * part) >> 8))
        };
        let columns = self.columns(u, v, |point| {
            point.color.map(|value| i32::from(value) << 7 | 0x7F)
        });
        let points = columns.map(|points| mix_line(points, &v.parts, mix, |_, _| ()).0);
        let color = mix_line(points, &u.parts, mix, |_, _| ()).0;
        color.map(|value| (value >> 7) as u8)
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
