//! Divides the triangles of a draw into groups that do not overlap.
//!
//! The shader reads the colors from before its group. Thus two triangles of a group must not have a
//! pixel in common. See docs/design.md#old-colors

use super::{shapes::Triangle, tiles::Tiles};
use psp_core::graphics_engine::state::Area;
use std::ops::Range;

type Point = [f64; 2];
pub type Corners = [Point; 3];

/// With more triangles than this, the search uses the tiles. See docs/speed.md#a-faster-search-for-groups
const FEW: usize = 16;

/// Many draws use one table of tiles, because a new table for each draw is slow.
pub struct GroupSearch {
    tiles: Tiles,
    /// The triangles in the table have numbers below this one.
    end: usize,
}

impl GroupSearch {
    pub fn new() -> Self {
        Self {
            tiles: Tiles::new(),
            end: 0,
        }
    }

    /// The groups have the sequence of the triangles.
    pub fn groups(&mut self, shapes: &[Corners]) -> Vec<Range<usize>> {
        if shapes.len() <= FEW {
            return divide(shapes, |group, shape| {
                shapes[group].iter().any(|other| overlap(shape, other))
            });
        }
        let first = self.end;
        divide(shapes, |group, shape| {
            let range = (first + group.start, first + group.end);
            let overlaps = |other: usize| overlap(shape, &shapes[other - first]);
            let result = self.tiles.any(shape, range, overlaps);
            self.tiles.add(range.1, shape);
            self.end = range.1 + 1;
            result
        })
    }
}

/// `overlaps` tells if a triangle overlaps one of the present group, which ends before it.
fn divide(
    shapes: &[Corners],
    mut overlaps: impl FnMut(Range<usize>, &Corners) -> bool,
) -> Vec<Range<usize>> {
    let mut groups = Vec::new();
    let mut start = 0;
    for (index, shape) in shapes.iter().enumerate() {
        if is_one_point(shape) {
            continue;
        }
        if overlaps(start..index, shape) {
            groups.push(start..index);
            start = index;
        }
    }
    if start < shapes.len() {
        groups.push(start..shapes.len());
    }
    groups
}

/// The pixels that the triangles can change. Returns nothing if there are none.
pub fn covered_area(triangles: &[Corners], area: Area) -> Option<Area> {
    let triangles = triangles.iter().filter(|triangle| has_area(triangle));
    let positions = triangles.flatten();
    let range = |axis: usize, start: u32, end: u32| {
        let values = positions.clone().map(|position| position[axis]);
        // The conversion changes a negative number into 0.
        let first = values.clone().fold(f64::INFINITY, f64::min).floor() as u32;
        let after = values.fold(0.0, f64::max).ceil() as u32;
        let last = after.checked_sub(1)?.min(end);
        let first = first.max(start);
        (first <= last).then_some((first, last))
    };
    let (left, right) = range(0, area.start.0, area.end.0)?;
    let (top, bottom) = range(1, area.start.1, area.end.1)?;
    Some(Area {
        start: (left, top),
        end: (right, bottom),
    })
}

/// The clip shader writes such a triangle if a shape needs only one or none. It has no pixels, because
/// each point, line or rectangle with pixels has different corners.
pub fn is_one_point(&[first, second, third]: &Corners) -> bool {
    let is_at_first = |corner: Point| (0..2).all(|axis| corner[axis] - first[axis] == 0.0);
    is_at_first(second) && is_at_first(third)
}

/// The box around the triangle has an area. If the triangle in it has none, the copy is only larger.
fn has_area(triangle: &Corners) -> bool {
    (0..2).all(|axis| {
        let values = triangle.map(|corner| corner[axis]);
        smallest(values) < largest(values)
    })
}

pub fn corners(triangle: &Triangle) -> Corners {
    triangle.map(|vertex| [vertex.position[0], vertex.position[1]].map(f64::from))
}

/// Two triangles are apart if all corners of one are behind an edge of the other. Triangles with
/// only an edge in common are also apart, because the GPU draws a pixel on it one time.
pub fn overlap(first: &Corners, second: &Corners) -> bool {
    !(is_one_point(first)
        || is_one_point(second)
        || is_apart_by_box(first, second)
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

pub fn largest([a, b, c]: [f64; 3]) -> f64 {
    a.max(b).max(c)
}

pub fn smallest([a, b, c]: [f64; 3]) -> f64 {
    a.min(b).min(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compares all pairs.
    fn slow_groups(shapes: &[Corners]) -> Vec<Range<usize>> {
        let mut groups = Vec::new();
        let mut start = 0;
        for index in 1..=shapes.len() {
            let overlaps = |shape| {
                shapes[start..index]
                    .iter()
                    .any(|other| overlap(shape, other))
            };
            if shapes.get(index).is_none_or(overlaps) {
                groups.push(start..index);
                start = index;
            }
        }
        groups
    }

    struct Random(u32);

    impl Random {
        fn below(&mut self, end: u32) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            f64::from((self.0 >> 8) % end)
        }

        /// The place can be out of the screen, and the size can be 0 or larger than the screen.
        fn triangle(&mut self) -> Corners {
            let size = [2, 20, 90, 1500][self.below(4) as usize];
            let place = [(); 2].map(|()| self.below(1400) - 200.0);
            let mut corners = [(); 3].map(|()| place.map(|at| at + self.below(size)));
            if self.below(50) < 1.0 {
                corners = corners.map(|[x, _]| [x, f64::NAN]);
            }
            corners
        }
    }

    /// One search has all draws, so the table also has the triangles of the draws before.
    #[test]
    fn the_tiles_do_not_change_the_groups() {
        let mut search = GroupSearch::new();
        for seed in 1..=200 {
            let mut random = Random(seed);
            let count = random.below(300) as usize;
            let shapes: Vec<Corners> = (0..count).map(|_| random.triangle()).collect();
            assert_eq!(search.groups(&shapes), slow_groups(&shapes), "seed {seed}");
        }
    }

    /// The corners are at the sides of the tiles, out of the screen, or have no place.
    #[test]
    fn the_limit_of_the_tiles_does_not_change_the_groups() {
        const PLACES: [f64; 16] = [
            -33.0,
            -0.0,
            0.0,
            31.0,
            32.0,
            32.5,
            33.0,
            64.0,
            96.0,
            512.0,
            992.0,
            1023.0,
            1024.0,
            1057.0,
            f64::INFINITY,
            f64::NAN,
        ];
        let mut search = GroupSearch::new();
        let mut random = Random(1);
        let mut lengths = [0; 2];
        for count in (0..400).flat_map(|_| FEW - 2..=FEW + 3) {
            // With few places, most triangles overlap. The last two places are not usual.
            let places = [4, 14, 14, 16][random.below(4) as usize];
            let mut triangle = || {
                let place = [(); 2].map(|()| random.below(places) as usize);
                [(); 3].map(|()| {
                    place.map(|at| PLACES[(at + random.below(3) as usize) % places as usize])
                })
            };
            let shapes: Vec<Corners> = (0..count).map(|_| triangle()).collect();
            let expected = slow_groups(&shapes);
            assert_eq!(search.groups(&shapes), expected, "{shapes:?}");
            lengths[usize::from(count > FEW)] += expected.len();
        }
        assert!(lengths.iter().all(|&groups| groups > 2_000), "{lengths:?}");
    }

    /// The clip shader writes many of them, because it always writes two triangles for a shape.
    fn point(random: &mut Random) -> Corners {
        [[(); 2].map(|()| random.below(1400) - 200.0); 3]
    }

    /// The comparison of the sides gives the same result as the rule for these triangles.
    #[test]
    fn a_triangle_at_one_point_overlaps_no_other() {
        let mut random = Random(1);
        let mut place = || random.below(40) - 4.0;
        for _ in 0..10_000 {
            let other = [(); 3].map(|()| [place(), place()]);
            let point = [[place(), place()]; 3];
            assert!(has_edge_between(&point, &other), "{point:?} {other:?}");
            assert!(!overlap(&point, &other) && !overlap(&other, &point));
        }
        let endless = [[0.0, 0.0], [f64::INFINITY, 0.0], [0.0, f64::INFINITY]];
        assert!(!overlap(&[[1.0; 2]; 3], &endless) && !overlap(&endless, &[[1.0; 2]; 3]));
    }

    #[test]
    fn triangles_at_one_point_do_not_change_the_groups() {
        let mut search = GroupSearch::new();
        for seed in 1..=200 {
            let mut random = Random(seed);
            let count = random.below(300) as usize;
            let mut shape = || {
                if random.below(4) < 3.0 {
                    point(&mut random)
                } else {
                    random.triangle()
                }
            };
            let shapes: Vec<Corners> = (0..count).map(|_| shape()).collect();
            assert_eq!(search.groups(&shapes), slow_groups(&shapes), "seed {seed}");
        }
    }

    /// If they are in the table, the search compares each of them with all others at its place.
    #[test]
    fn a_triangle_at_one_point_is_not_in_the_table() {
        let mut search = GroupSearch::new();
        let groups = search.groups(&[[[5.0; 2]; 3]; 100]);
        assert_eq!((groups.len(), search.end), (1, 0));
    }

    /// The squares of a net have edges in common, so all of them are one group.
    #[test]
    fn a_net_is_one_group() {
        let corner = |x: u32, y: u32| [f64::from(x) * 7.0, f64::from(y) * 5.0];
        let squares = (0..50).flat_map(|y| (0..60).map(move |x| (x, y)));
        let shapes: Vec<Corners> = squares
            .flat_map(|(x, y)| {
                let [right, below] = [corner(x + 1, y), corner(x, y + 1)];
                [
                    [corner(x, y), right, below],
                    [right, below, corner(x + 1, y + 1)],
                ]
            })
            .collect();
        assert_eq!(GroupSearch::new().groups(&shapes).len(), 1);
    }
}
