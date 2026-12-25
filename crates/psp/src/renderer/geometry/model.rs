//! A draw in model coordinates or a surface in through mode, for the shaders `transform.comp` and `clip.comp`.

use super::{
    super::{shapes, switches},
    CLIP_VERTEX_SIZE, POINT_SIZE,
    bones::Bones,
    light::{self, DIFFUSE_AND_SPECULAR, Lighting},
    matrix::{Matrix, combine},
    surface::Grid,
};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Primitive, Shape, Vertex},
        state::{Light, State},
    },
};

pub struct Model {
    /// The vertices, or the control points of a surface.
    pub points: Vec<Vertex>,
    pub bones: Option<Bones>,
    pub grid: Option<Grid>,
    /// Three vertices for each shape. See `Kind`.
    pub corners: Vec<[u32; 3]>,
    pub transformation: Transformation,
    pub clipping: Clipping,
}

/// The last three numbers are 0 until the renderer knows the place of the draw in the buffers.
#[derive(Clone, Copy)]
pub struct Transformation {
    world: Matrix,
    /// From model coordinates to clip coordinates.
    clip: Matrix,
    texture_matrix: Matrix,
    /// The lights for S and T of an environment texture.
    lights: [[f32; 4]; 2],
    viewers: [[f32; 4]; 2],
    /// From model coordinates to Z of the view.
    view_depth: [f32; 4],
    lighting: Lighting,
    texture_scale: [f32; 2],
    texture_offset: [f32; 2],
    texture_mode: u32,
    matrix_input: u32,
    has_reversed_normals: u32,
    has_fog: u32,
    fog_end: f32,
    fog_slope: f32,
    is_through: u32,
    first_point: u32,
    first_result: u32,
    count: u32,
}

/// A switch is 1 or 0.
#[derive(Clone, Copy)]
pub struct Clipping {
    viewport_scale: [f32; 3],
    is_depth_clamped: u32,
    viewport_center: [f32; 3],
    is_smooth: u32,
    screen_offset: [f32; 2],
    kind: Kind,
    is_through: u32,
}

/// The shape of three vertices. The shader has the same numbers.
#[repr(u32)]
#[derive(Clone, Copy)]
enum Kind {
    Triangle,
    /// The first vertex.
    Point,
    /// The first and the second vertex.
    Line,
    /// The first and the second vertex.
    Rectangle,
    /// The third vertex selects the half of the rectangle that contains it.
    HalfRectangle,
}

impl Model {
    pub fn new(draw: &Draw<'_>, state: &State) -> Result<Self, Fault> {
        let (grid, (kind, corners)) = match draw.shape {
            Shape::Primitive(primitive) | Shape::Screen(primitive) => {
                let vertices: Vec<u32> = (0..draw.vertices.len() as u32).collect();
                (None, corners(primitive, &vertices, state))
            }
            Shape::Surface(surface) => {
                let grid = Grid::new(&surface, state)?;
                let primitive = switches::primitive(draw, state);
                let shapes = if primitive == Primitive::Lines {
                    (Kind::Line, grid.lines())
                } else if primitive == Primitive::Points {
                    (Kind::Point, grid.points())
                } else {
                    (Kind::Triangle, grid.triangles())
                };
                (Some(grid), shapes)
            }
        };
        Ok(Self {
            points: draw.vertices.to_vec(),
            bones: Bones::new(state),
            grid,
            corners,
            transformation: transformation(state),
            clipping: clipping(kind, state),
        })
    }

    /// The number of result triangles for each shape.
    pub fn shape_size(&self) -> usize {
        let halves = if matches!(self.clipping.kind, Kind::HalfRectangle) {
            2
        } else {
            1
        };
        halves * super::RESULTS as usize
    }

    /// The bytes of the points and of the vertices in the buffers of the GPU.
    pub fn buffer_sizes(&self) -> [usize; 2] {
        let from_surface = self.grid.as_ref().map_or(0, Grid::len);
        let points = self.points.len() + from_surface as usize;
        let vertices = self.vertex_count() as usize;
        [
            points * POINT_SIZE as usize,
            vertices * CLIP_VERTEX_SIZE as usize,
        ]
    }

    /// The number of vertices after the shader for surfaces.
    pub fn vertex_count(&self) -> u32 {
        match &self.grid {
            Some(grid) => grid.len(),
            None => self.points.len() as u32,
        }
    }
}

fn corners(primitive: Primitive, vertices: &[u32], state: &State) -> (Kind, Vec<[u32; 3]>) {
    let pairs = vertices.as_chunks().0.iter();
    let line = |&[first, last]: &[u32; 2]| [first, last, last];
    match primitive {
        Primitive::Triangles => (Kind::Triangle, vertices.as_chunks().0.to_vec()),
        Primitive::TriangleStrip => (Kind::Triangle, shapes::strip(vertices)),
        Primitive::TriangleFan => (Kind::Triangle, shapes::fan(vertices)),
        Primitive::Points => (Kind::Point, vertices.iter().map(|&at| [at; 3]).collect()),
        Primitive::Lines => (Kind::Line, pairs.map(line).collect()),
        Primitive::LineStrip => (Kind::Line, vertices.array_windows().map(line).collect()),
        Primitive::Rectangles if state.fog().is_some() => {
            let halves =
                |&[first, second]: &[u32; 2]| [[first, second, first], [first, second, second]];
            (Kind::HalfRectangle, pairs.flat_map(halves).collect())
        }
        Primitive::Rectangles => (Kind::Rectangle, pairs.map(line).collect()),
    }
}

impl Transformation {
    /// The structure in the shader has the same sequence. It ends at a multiple of 16 bytes.
    pub fn words(&self) -> impl Iterator<Item = u32> {
        let matrices = [&self.world, &self.clip, &self.texture_matrix].into_iter();
        let vectors = matrices.flatten().chain(&self.lights).chain(&self.viewers);
        let vectors = vectors.chain([&self.view_depth]).flatten();
        let mapping = self.texture_scale.iter().chain(&self.texture_offset);
        let switches = [
            self.texture_mode,
            self.matrix_input,
            self.has_reversed_normals,
            self.has_fog,
            self.fog_end.to_bits(),
            self.fog_slope.to_bits(),
            self.is_through,
            self.first_point,
            self.first_result,
            self.count,
            0,
            0,
        ];
        let bits = |number: &f32| number.to_bits();
        let numbers = vectors.map(bits).chain(self.lighting.words());
        numbers.chain(mapping.map(bits)).chain(switches)
    }

    /// The place of the vertices in the buffers.
    pub fn at(self, first_point: u32, first_result: u32, count: u32) -> Self {
        Self {
            first_point,
            first_result,
            count,
            ..self
        }
    }
}

impl Clipping {
    /// The structure in the shader has the same sequence. It ends at a multiple of 16 bytes.
    pub fn words(&self, first_result: u32) -> impl Iterator<Item = u32> + use<> {
        let [scale_x, scale_y, scale_z] = self.viewport_scale.map(f32::to_bits);
        let [center_x, center_y, center_z] = self.viewport_center.map(f32::to_bits);
        let [offset_x, offset_y] = self.screen_offset.map(f32::to_bits);
        [
            scale_x,
            scale_y,
            scale_z,
            self.is_depth_clamped,
            center_x,
            center_y,
            center_z,
            self.is_smooth,
            offset_x,
            offset_y,
            self.kind as u32,
            self.is_through,
            first_result,
            0,
            0,
            0,
        ]
        .into_iter()
    }
}

fn transformation(state: &State) -> Transformation {
    let (texture, values) = (state.texture_mapping(), state.projection_matrix());
    let projection =
        std::array::from_fn(|column| std::array::from_fn(|row| values[column * 4 + row]));
    let world = columns(&state.world_matrix());
    let world_view = combine(&world, &columns(&state.view_matrix()));
    let fog = state.fog();
    let lights = [texture.lights.0, texture.lights.1].map(|light| state.light(light as u8));
    Transformation {
        world,
        clip: combine(&world_view, &projection),
        texture_matrix: columns(&state.texture_matrix()),
        lights: lights.map(|light| place_or_direction(&light)),
        viewers: lights.map(|light| viewer(&light, state)),
        view_depth: world_view.map(|column| column[2]),
        lighting: Lighting::new(state),
        texture_scale: texture.scale.into(),
        texture_offset: texture.offset.into(),
        texture_mode: texture.mode,
        matrix_input: texture.projection,
        has_reversed_normals: state.has_reversed_normals().into(),
        has_fog: fog.is_some().into(),
        fog_end: fog.map_or(0.0, |fog| fog.end),
        fog_slope: fog.map_or(0.0, |fog| fog.slope),
        is_through: state.vertex_type().is_through.into(),
        first_point: 0,
        first_result: 0,
        count: 0,
    }
}

/// The fourth number is 1 for a light with a place, and 0 for a directional light.
fn place_or_direction(light: &Light) -> [f32; 4] {
    let [x, y, z] = light.position;
    [
        x,
        y,
        z,
        if light::is_directional(light) {
            0.0
        } else {
            1.0
        },
    ]
}

/// The direction to the viewer in world coordinates, with the length 1. It is 0 if the light has no
/// specular part. See docs/hardware/graphics-engine.md#light
fn viewer(light: &Light, state: &State) -> [f32; 4] {
    if light.components != DIFFUSE_AND_SPECULAR {
        return [0.0; 4];
    }
    let [x, y, z] = light::viewer(state);
    [x, y, z, 0.0]
}

/// The fourth row is 0, 0, 0, 1.
pub fn columns(matrix: &[f32; 12]) -> Matrix {
    std::array::from_fn(|column| {
        let [x, y, z] = std::array::from_fn(|row| matrix[column * 3 + row]);
        [x, y, z, if column == 3 { 1.0 } else { 0.0 }]
    })
}

fn clipping(kind: Kind, state: &State) -> Clipping {
    let viewport = state.viewport();
    Clipping {
        viewport_scale: viewport.scale,
        is_depth_clamped: state.is_depth_clamped().into(),
        viewport_center: viewport.center,
        is_smooth: state.has_smooth_shading().into(),
        screen_offset: state.screen_offset().into(),
        kind,
        is_through: state.vertex_type().is_through.into(),
    }
}

/// The structure `Point` in the shader has the same sequence.
pub fn point_bytes(point: &Vertex) -> impl Iterator<Item = u8> {
    let texture = point.texture.map(f32::to_ne_bytes).into_iter();
    let vectors = point.normal.into_iter().chain(point.position);
    let words = texture.chain([point.color]);
    words.chain(vectors.map(f32::to_ne_bytes)).flatten()
}
