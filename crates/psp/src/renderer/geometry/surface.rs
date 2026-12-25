//! A curved surface, for the shader `surface.comp`.

use super::{
    super::switches::unsupported,
    curve::{Curve, Sample, curve},
};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Surface, SurfaceKind},
        state::State,
    },
};

/// The GE has no limit that we know. This one keeps the memory of the GPU small.
const MOST_VERTICES: u32 = 1 << 20;

/// The locations of the vertices of a surface.
pub struct Grid {
    /// The samples along U and then along V.
    pub samples: Vec<Sample>,
    pub settings: Settings,
    parts: (u32, u32),
    /// The number of divisions along U.
    divisions_in_patch: u32,
}

/// The block in the shader has the same sequence. A switch is 1 or 0. The last three numbers are 0
/// until the renderer knows the place of the surface in the buffers.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Settings {
    size: [u32; 2],
    row_size: u32,
    has_texture: u32,
    has_color: u32,
    has_opposite_front: u32,
    first_sample: u32,
    first_point: u32,
    first_result: u32,
}

impl Grid {
    pub fn new(surface: &Surface, state: &State) -> Result<Self, Fault> {
        let edges = match surface.kind {
            SurfaceKind::Bezier => (0, 0),
            SurfaceKind::Spline { edges } => edges,
        };
        let divisions = state.patch().divisions;
        let u = curve(surface.kind, surface.points.0, edges.0, divisions.0);
        let v = curve(surface.kind, surface.points.1, edges.1, divisions.1);
        let size = [&u, &v].map(|curve: &Curve| curve.samples.len() as u32);
        // Each number has less than 16 bits.
        if size[0] * size[1] > MOST_VERTICES {
            let what = "a surface with too many triangles";
            return Err(unsupported(what, size[0] * size[1]));
        }
        let kind = state.vertex_type();
        Ok(Self {
            settings: Settings {
                size,
                row_size: surface.points.0,
                has_texture: (kind.texture != 0).into(),
                has_color: (kind.color != 0).into(),
                has_opposite_front: state.patch().front_face,
                first_sample: 0,
                first_point: 0,
                first_result: 0,
            },
            parts: (u.samples_in_part, v.samples_in_part),
            divisions_in_patch: divisions.0.max(1),
            samples: [u.samples, v.samples].concat(),
        })
    }

    /// The number of vertices.
    pub fn len(&self) -> u32 {
        let [u, v] = self.settings.size;
        u * v
    }

    /// The vertices of each triangle, in the sequence of the GE.
    pub fn triangles(&self) -> Vec<[u32; 3]> {
        let divisions = self.divisions().into_iter();
        let triangles = divisions.flat_map(|(_, [start, right, below, end])| {
            [[start, below, right], [right, below, end]]
        });
        triangles.collect()
    }

    /// The two ends of each line, in the sequence of the GE. The third vertex has no effect.
    /// See docs/hardware/graphics-engine.md#lines-and-points-of-a-surface
    pub fn lines(&self) -> Vec<[u32; 3]> {
        let mut lines = Vec::new();
        for (u, [start, right, below, end]) in self.divisions() {
            lines.extend([[start, below, below], [below, right, right]]);
            if (u + 1).is_multiple_of(self.divisions_in_patch) {
                lines.push([right, end, end]);
            }
        }
        lines
    }

    pub fn points(&self) -> Vec<[u32; 3]> {
        (0..self.len()).map(|at| [at; 3]).collect()
    }

    /// The number along U in its part, and the four vertices of each division.
    fn divisions(&self) -> Vec<(u32, [u32; 4])> {
        let ([u_size, v_size], (u_part, v_part)) = (self.settings.size, self.parts);
        let mut divisions = Vec::new();
        for u_start in (0..u_size).step_by(u_part as usize) {
            for v_start in (0..v_size).step_by(v_part as usize) {
                for v in v_start..v_start + v_part - 1 {
                    for u in 0..u_part - 1 {
                        let start = v * u_size + u_start + u;
                        let below = start + u_size;
                        divisions.push((u, [start, start + 1, below, below + 1]));
                    }
                }
            }
        }
        divisions
    }
}

impl Settings {
    /// The place of the surface in the buffers.
    pub fn at(self, first_sample: u32, first_point: u32, first_result: u32) -> Self {
        Self {
            first_sample,
            first_point,
            first_result,
            ..self
        }
    }
}
