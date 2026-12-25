use super::{
    recorder::{Call, Recorder},
    *,
};
use psp_core::graphics_engine::renderer::Vertex;

pub const VERTICES: u32 = 0x118;
pub const INDICES: u32 = 0x11C;
pub const VERTEX_DATA: u32 = START + 0x1000;
pub const INDEX_DATA: u32 = START + 0x2000;
/// These commands use the high bits of `BASE`.
const VERTEX_ADDRESS: u32 = 0x0100_2000;
const INDEX_ADDRESS: u32 = 0x0200_3000;
const VERTEX_TYPE: u32 = 0x1200_0000;
const DRAW_POINTS: u32 = 0x0400_0000;
pub const TEXTURE_ON: u32 = 0x1E00_0001;
const CLEAR_ON: u32 = 0xD300_0001;

const THROUGH: u32 = 1 << 23;
const POSITION_16: u32 = 2 << 7;
const POSITION_FLOAT: u32 = 3 << 7;
const TEXTURE_16: u32 = 2;
const TEXTURE_FLOAT: u32 = 3;
const INDEX_8: u32 = 1 << 11;
const INDEX_16: u32 = 2 << 11;
const INDEX_32: u32 = 3 << 11;

pub struct Points {
    pub bench: Bench,
    pub recorder: Recorder,
}

impl Points {
    pub fn new(vertices: &[u32]) -> Self {
        let recorder = Recorder::default();
        let engine = GraphicsEngine::with_renderer(Box::new(recorder.clone()));
        let mut bench = Bench::with_engine(engine);
        bench.store(VERTEX_DATA, vertices);
        Self { bench, recorder }
    }

    /// Runs some commands and then draws points.
    pub fn draw(&mut self, kind: u32, commands: &[u32], count: u32) -> Result<Vec<Vertex>, Fault> {
        let start = [BASE, VERTEX_ADDRESS, INDEX_ADDRESS, VERTEX_TYPE | kind];
        let end = [DRAW_POINTS | count, END];
        self.bench.run(&[&start, commands, &end].concat())?;
        match self.recorder.take().swap_remove(0) {
            Call::Draw { vertices, .. } => Ok(vertices),
            Call::WriteBack => panic!("there was no draw"),
        }
    }
}

fn draw(vertices: &[u32], kind: u32, count: u32) -> Vec<Vertex> {
    Points::new(vertices).draw(kind, &[], count).unwrap()
}

/// The points of the index tests have only an X coordinate.
fn columns(vertices: &[Vertex]) -> Vec<f32> {
    vertices.iter().map(|vertex| vertex.position[0]).collect()
}

#[test]
fn a_vertex_has_texture_coordinates_a_color_and_a_position() {
    // The size is 14 bytes, and the color needs an alignment of 4. Thus the next one is at 16.
    let data = [
        0xFFFF_0001,
        0x8040_2010,
        0xFFFE_0003,
        0xAAAA_0004,
        0x0006_0005,
        0xFFFF_FFFF,
        0x0008_0007,
        0xAAAA_0009,
    ];
    let expected = [
        Vertex {
            texture: [1.0, 65535.0],
            color: [0x10, 0x20, 0x40, 0x80],
            position: [3.0, -2.0, 4.0],
            ..Vertex::default()
        },
        Vertex {
            texture: [5.0, 6.0],
            color: [0xFF; 4],
            position: [7.0, 8.0, 9.0],
            ..Vertex::default()
        },
    ];
    let kind = THROUGH | POSITION_16 | 7 << 2 | TEXTURE_16;
    assert_eq!(draw(&data, kind, 2), expected);
}

/// The position has 3 bytes after the color, so the size is 8 bytes.
#[test]
fn a_position_of_8_bits_is_0() {
    let data = [0xFFFF_FFFF, 0x0003_0201, 0x0403_0201, 0x0003_0201];
    let vertices = draw(&data, THROUGH | 1 << 7 | 7 << 2, 2);
    assert_eq!(vertices[1].color, [1, 2, 3, 4]);
    assert_eq!([vertices[0].position, vertices[1].position], [[0.0; 3]; 2]);
}

#[test]
fn a_floating_point_depth_has_limits() {
    let kind = THROUGH | POSITION_FLOAT | TEXTURE_FLOAT;
    for (depth, expected) in [(-1.0, 0.0), (0.5, 0.5), (65535.0, 65535.0), (1e6, 65535.0)] {
        let data = [0.25_f32, 0.5, -3.5, 4.5, depth].map(f32::to_bits);
        let vertex = draw(&data, kind, 1)[0];
        assert_eq!(vertex.texture, [0.25, 0.5]);
        assert_eq!(vertex.position, [-3.5, 4.5, expected], "{depth}");
    }
}

#[test]
fn each_color_format_has_an_alpha_value() {
    let cases = [
        (4, 0x07E1, [8, 255, 0, 255]),
        (5, 0x83E1, [8, 255, 0, 255]),
        (5, 0x7C00, [0, 0, 255, 0]),
        (6, 0x80F1, [17, 255, 0, 0x88]),
    ];
    for (format, color, expected) in cases {
        // The color has 2 bytes, and then X follows.
        let data = [7 << 16 | color, 0];
        let vertex = draw(&data, THROUGH | POSITION_16 | format << 2, 1)[0];
        assert_eq!(vertex.color, expected, "format {format}, color {color:#x}");
        assert_eq!(columns(&[vertex]), [7.0]);
    }
}

#[test]
fn a_vertex_without_a_color_has_the_ambient_color_of_the_material() {
    let material = [0x5533_2211, 0x5800_0044];
    let vertices = Points::new(&[0, 0]).draw(THROUGH | POSITION_16, &material, 1);
    assert_eq!(vertices.unwrap()[0].color, [0x11, 0x22, 0x33, 0x44]);
}

#[test]
fn indices_select_the_vertices() {
    // The X coordinates are 10, 11 and 12.
    let data = [10, 11 << 16, 0, 12, 0];
    let cases = [
        (INDEX_8, [0x0001_0002, 0], 3, vec![12.0, 10.0, 11.0], 3),
        (INDEX_16, [0x0001_0002, 0], 2, vec![12.0, 11.0], 4),
        // The GE ignores the high half.
        (INDEX_32, [2, 0xFFFF_0001], 2, vec![12.0, 11.0], 8),
    ];
    for (kind, indices, count, expected, size) in cases {
        let mut points = Points::new(&data);
        points.bench.store(INDEX_DATA, &indices);
        let vertices = points.draw(THROUGH | POSITION_16 | kind, &[], count);
        assert_eq!(columns(&vertices.unwrap()), expected);
        assert_eq!(points.bench.read(INDICES), INDEX_DATA + size);
        assert_eq!(points.bench.read(VERTICES), VERTEX_DATA);
    }
}

#[test]
fn a_vertex_type_that_we_do_not_emulate_is_a_fault() {
    let cases = [
        0,
        POSITION_16 | 1 << 2,
        POSITION_16 | 1 << 13,
        THROUGH,
        THROUGH | POSITION_16 | 1,
        THROUGH | POSITION_16 | 1 << 2,
        THROUGH | POSITION_16 | 3 << 2,
        THROUGH | POSITION_16 | 1 << 5,
        THROUGH | POSITION_16 | 1 << 9,
        THROUGH | POSITION_16 | 1 << 13,
        THROUGH | POSITION_16 | 1 << 18,
    ];
    for kind in cases {
        let fault = Points::new(&[]).draw(kind, &[], 1).unwrap_err();
        assert!(
            matches!(fault, Fault::Unsupported { value, .. } if value == kind),
            "{kind:#x}: {fault}"
        );
    }
}

#[test]
fn a_texture_needs_texture_coordinates() {
    let kind = THROUGH | POSITION_16;
    let fault = Points::new(&[]).draw(kind, &[TEXTURE_ON], 1).unwrap_err();
    assert!(fault.to_string().contains("coordinates"), "{fault}");

    let clear = Points::new(&[]).draw(kind, &[TEXTURE_ON, CLEAR_ON], 1);
    assert!(clear.is_ok(), "the clear mode does not use the texture");
}

#[test]
fn addresses_need_the_alignment_of_the_largest_part() {
    let cases = [
        (THROUGH | POSITION_16, 1, VERTEX_DATA + 1),
        (THROUGH | POSITION_16 | 7 << 2, 2, VERTEX_DATA + 2),
        (THROUGH | POSITION_FLOAT, 2, VERTEX_DATA + 2),
    ];
    for (kind, offset, address) in cases {
        let fault = Points::new(&[]).draw(kind, &[VERTEX_ADDRESS + offset], 1);
        assert_eq!(fault, Err(Fault::Unaligned(PhysAddr(address))));
    }
    for (index, offset) in [(INDEX_16, 1), (INDEX_32, 2)] {
        let kind = THROUGH | POSITION_16 | index;
        let fault = Points::new(&[]).draw(kind, &[INDEX_ADDRESS + offset], 1);
        assert_eq!(fault, Err(Fault::Unaligned(PhysAddr(INDEX_DATA + offset))));
    }
}
