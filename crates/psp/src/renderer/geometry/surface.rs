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
            samples: [u.samples, v.samples].concat(),
        })
    }

    /// The number of vertices.
    pub fn len(&self) -> u32 {
        let [u, v] = self.settings.size;
        u * v
    }

    /// The vertices of each triangle, in the sequence of the GE.
    pub fn corners(&self) -> Vec<[u32; 3]> {
        let ([u_size, v_size], (u_part, v_part)) = (self.settings.size, self.parts);
        let part = |start: u32, size: u32| start..start + size - 1;
        let mut corners = Vec::new();
        for u_start in (0..u_size).step_by(u_part as usize) {
            for v_start in (0..v_size).step_by(v_part as usize) {
                for v in part(v_start, v_part) {
                    for u in part(u_start, u_part) {
                        let (top, below) = (v * u_size + u, (v + 1) * u_size + u);
                        corners.push([top, below, top + 1]);
                        corners.push([top + 1, below, below + 1]);
                    }
                }
            }
        }
        corners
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
