//! Divides the triangles of a draw into groups that do not overlap.
//!
//! The shader reads the colors from before its group. Thus two triangles of a group must not have a
//! pixel in common. See docs/design.md#old-colors

use super::shapes::Triangle;
use std::ops::Range;

type Point = [f64; 2];
type Corners = [Point; 3];

/// The groups have the sequence of the triangles.
pub fn groups(triangles: &[Triangle]) -> Vec<Range<usize>> {
    let shapes: Vec<Corners> = triangles.iter().map(corners).collect();
    let mut groups = Vec::new();
    let mut start = 0;
    for (index, shape) in shapes.iter().enumerate() {
        if shapes[start..index]
            .iter()
            .any(|other| overlap(shape, other))
        {
            groups.push(start..index);
            start = index;
        }
    }
    if start < shapes.len() {
        groups.push(start..shapes.len());
    }
    groups
}

fn corners(triangle: &Triangle) -> Corners {
    triangle.map(|vertex| [vertex.position[0], vertex.position[1]].map(f64::from))
}

/// Two triangles are apart if all corners of one are behind an edge of the other. Triangles with
/// only an edge in common are also apart, because the GPU draws a pixel on it one time.
fn overlap(first: &Corners, second: &Corners) -> bool {
    !(is_apart_by_box(first, second)
        || has_edge_between(first, second)
        || has_edge_between(second, first))
}

/// This test is not necessary for the result, but it is fast.
fn is_apart_by_box(first: &Corners, second: &Corners) -> bool {
    (0..2).any(|axis| {
        let [first, second] = [first, second].map(|corners| corners.map(|corner| corner[axis]));
        largest(first) <= smallest(second) || largest(second) <= smallest(first)
    })
}

/// A triangle without an area has no pixels, so it is apart from all others.
fn has_edge_between(triangle: &Corners, other: &Corners) -> bool {
    let &[a, b, c] = triangle;
    [(a, b, c), (b, c, a), (c, a, b)]
        .into_iter()
        .any(|(start, end, inside)| {
            let inside = side(start, end, inside);
            other
                .iter()
                .all(|&corner| side(start, end, corner) * inside <= 0.0)
        })
}

/// The sign gives the side of the line that has the point.
fn side(start: Point, end: Point, point: Point) -> f64 {
    let ([x0, y0], [x1, y1], [x, y]) = (start, end, point);
    (x1 - x0) * (y - y0) - (y1 - y0) * (x - x0)
}

fn largest([a, b, c]: [f64; 3]) -> f64 {
    a.max(b).max(c)
}

fn smallest([a, b, c]: [f64; 3]) -> f64 {
    a.min(b).min(c)
}
