//! Finds the pixels of a line from the definition in docs/hardware/graphics-engine.md#lines. It
//! examines each pixel alone, so it is slow, and it has no steps along the line.

/// X and Y in 1/16 pixel.
pub type Point = [i64; 2];

/// The distance from the center of a pixel to a corner of its diamond.
const HALF: i64 = 8;

pub fn has_pixel([start, end]: [Point; 2], x: u32, y: u32) -> bool {
    let center = [x, y].map(|at| i64::from(at) * 16 + HALF);
    let (mut start, mut end) = (minus(start, center), minus(end, center));
    let size = minus(end, start);
    if size[0].abs() <= size[1].abs() {
        // A line along Y has the same rules with X and Y exchanged.
        start.reverse();
        end.reverse();
    }
    start != end && !is_inside(end, 1) && touches(start, end)
}

fn minus(first: Point, second: Point) -> Point {
    [first[0] - second[0], first[1] - second[1]]
}

/// The point is a fraction with this divisor. The two upper sides are in the diamond, but not the
/// left corner and the right corner.
fn is_inside([x, y]: Point, divisor: i64) -> bool {
    let distance = x.abs() + y.abs() - HALF * divisor;
    distance < 0 || distance == 0 && y < 0
}

/// The distance to the center is smallest at an end of the line, or where X or Y is 0.
/// `has_pixel` examines the last end.
fn touches(start: Point, end: Point) -> bool {
    let size = minus(end, start);
    let crossings = (0..2).filter(|&axis| start[axis].signum() * end[axis].signum() < 0);
    let mut crossings = crossings.map(|axis| {
        let divisor = size[axis].abs();
        let steps = start[axis].abs();
        let at = |lane: usize| start[lane] * divisor + size[lane] * steps;
        ([at(0), at(1)], divisor)
    });
    is_inside(start, 1) || crossings.any(|(at, divisor)| is_inside(at, divisor))
}

/// The alpha of a smooth line: 128 on the line, and less for each 1/256 pixel along the shorter axis.
pub fn alpha([start, end]: [Point; 2], x: u32, y: u32) -> u32 {
    let center = [x, y].map(|at| i64::from(at) * 16 + HALF);
    let size = minus(end, start);
    let (long, short) = if size[0].abs() > size[1].abs() {
        (0, 1)
    } else {
        (1, 0)
    };
    let to_center = minus(center, start);
    let length = size[long].abs();
    // 1 / length with 16 bits after its first bit.
    let shift = length.ilog2() + 16;
    let reciprocal = (1 << shift) / length;
    // The change for 1/16 pixel has 14 bits after the point.
    let change = (-16 * size[short] * reciprocal) >> (shift - 14);
    let steps = to_center[long] * size[long].signum();
    let distance = (((16 * to_center[short]) << 14) + change * steps) >> 14;
    128 - distance.unsigned_abs() as u32
}
