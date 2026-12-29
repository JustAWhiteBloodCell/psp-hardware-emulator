//! Adjacent draws share one copy of their positions. See docs/design.md#positions-from-the-gpu

use crate::{
    bench::{Bench, RECTANGLES, TRIANGLES},
    model::{Random, assert_same, deep_bench, words},
    software_gpu,
    transformation::random_view,
};
use sdl3::gpu::Device;

/// A type of draw in the list.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// It needs the old colors, so the CPU reads its positions.
    Blended,
    Opaque,
    /// A blended rectangle in screen coordinates. The CPU knows its positions.
    Flat,
    /// The vertices are not sufficient for a triangle.
    Incomplete,
}

use Kind::{Blended, Flat, Incomplete, Opaque};

const CORNERS: u32 = 9;
const RECTANGLE: u32 = 0x3_0000;
/// The clip shader writes two triangles for each one. The CPU needs X and Y of their corners.
const BYTES: u64 = CORNERS as u64 * 2 * 8;
const CASES: [(&[Kind], u64); 7] = [
    (&[Blended; 10], 1),
    (&[Blended, Blended, Opaque, Blended, Blended], 2),
    (&[Blended, Blended, Flat, Blended, Blended], 1),
    (&[Blended, Blended, Incomplete, Blended, Blended], 1),
    // The ranges are at the start and at the end of the buffer.
    (&[Blended, Blended, Opaque, Opaque, Blended], 2),
    (&[Opaque, Blended, Blended, Blended, Opaque], 1),
    (&[Flat, Opaque, Blended, Blended, Blended, Flat], 1),
];

fn draw(kind: Kind, address: u32) -> Vec<u32> {
    let blending = match kind {
        Opaque => vec![0x2100_0000],
        Blended | Flat | Incomplete => vec![0x2100_0001, 0xDF00_0032],
    };
    let shape = match kind {
        Flat => [0x1280_011E, 0x0100_0000 | RECTANGLE, RECTANGLES | 2],
        Incomplete => [0x1200_019F, 0x0100_0000 | address, TRIANGLES | 2],
        Blended | Opaque => [0x1200_019F, 0x0100_0000 | address, TRIANGLES | CORNERS],
    };
    [&blending[..], &shape].concat()
}

/// Draws the list with different triangles for each draw.
fn draw_all(device: &Device, seed: u32, kinds: &[Kind], fewest_to_read: usize) -> Bench {
    let mut bench = deep_bench(device);
    let mut random = Random(seed);
    bench
        .renderer
        .borrow_mut()
        .set_fewest_to_read(fewest_to_read);
    bench.run(&random_view(&mut random)).unwrap();
    let rectangle = [
        [0, 0x80FF_FFFF, 3 | 4 << 16, 0],
        [0, 0x80FF_FFFF, 12 | 13 << 16, 0],
    ];
    bench.store(0x0800_0000 + RECTANGLE, rectangle.as_flattened());
    let mut list = vec![0x1008_0000];
    for (number, &kind) in (0..).zip(kinds) {
        let address = 0x2_0000 + number * 0x1000;
        let vertices: Vec<_> = (0..CORNERS).map(|_| random.vertex(1.0)).collect();
        bench.store(0x0800_0000 + address, &words(&vertices, 0, false));
        list.extend(draw(kind, address));
    }
    bench.run(&list).unwrap();
    bench
}

#[test]
fn adjacent_draws_share_one_copy() {
    software_gpu::run("position_copies::adjacent_draws_share_one_copy", |device| {
        for (kinds, copies) in CASES {
            for seed in 1..=4 {
                let name = format!("{kinds:?}, seed {seed}");
                let read = draw_all(device, seed, kinds, 0);
                let slow = draw_all(device, seed, kinds, usize::MAX);
                assert_same(&name, &read, &slow, 0);
                let counts = [&read, &slow].map(|bench| bench.renderer.borrow().position_copies());
                assert_eq!(counts, [copies, 0], "{name}");
                let blended = kinds.iter().filter(|kind| matches!(kind, Blended)).count() as u64;
                let bytes = [&read, &slow].map(|bench| bench.renderer.borrow().position_bytes());
                assert_eq!(bytes, [blended * BYTES, 0], "{name}");
            }
        }
    });
}
