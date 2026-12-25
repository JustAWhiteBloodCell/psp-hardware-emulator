//! Finds the triangles of a group that can be near a triangle, so `groups.rs` compares few pairs.
//! See docs/design.md#old-colors

use super::groups::{Corners, largest, smallest};
use std::ops::RangeInclusive;

/// The number of tiles in a line. All of them together have the 1024 x 1024 pixels of the screen
/// coordinates.
const ROW: usize = 32;
const TILE_SIDE: f64 = 32.0;
/// A triangle on more tiles is in a separate list.
const MOST_TILES: usize = 16;

/// The numbers of the triangles on each tile. A number from before the present group can stay in a
/// list, and it has no effect.
pub struct Tiles {
    tiles: Vec<Vec<usize>>,
    large: Vec<usize>,
}

impl Tiles {
    pub fn new() -> Self {
        Self {
            tiles: vec![Vec::new(); ROW * ROW],
            large: Vec::new(),
        }
    }

    pub fn add(&mut self, index: usize, triangle: &Corners) {
        match tiles(triangle) {
            Some(tiles) => tiles.for_each(|tile| self.tiles[tile].push(index)),
            None => self.large.push(index),
        }
    }

    /// Finds a triangle from `start` to `end` that is near this one and has the property.
    pub fn any(
        &self,
        triangle: &Corners,
        (start, end): (usize, usize),
        has_property: impl Fn(usize) -> bool,
    ) -> bool {
        // The numbers in a list become larger, so the present group is at its end.
        let is_in = |list: &[usize]| {
            let group = list.iter().rev().take_while(|&&index| index >= start);
            group.copied().any(&has_property)
        };
        match tiles(triangle) {
            Some(mut tiles) => is_in(&self.large) || tiles.any(|tile| is_in(&self.tiles[tile])),
            None => (start..end).any(has_property),
        }
    }
}

/// The tiles below the box around the triangle. Returns nothing if there are too many of them, or if
/// a corner has no place.
fn tiles(triangle: &Corners) -> Option<impl Iterator<Item = usize> + use<>> {
    if !triangle
        .as_flattened()
        .iter()
        .all(|value| value.is_finite())
    {
        return None;
    }
    let [columns, rows] = [0, 1].map(|axis| range(triangle.map(|corner| corner[axis])));
    let count = columns.clone().count() * rows.clone().count();
    let tiles = rows.flat_map(move |row| columns.clone().map(move |column| row * ROW + column));
    (count <= MOST_TILES).then_some(tiles)
}

/// A place out of the screen is on the nearest tile.
fn range(values: [f64; 3]) -> RangeInclusive<usize> {
    // The conversion changes a negative number into 0.
    let tile = |value: f64| ((value / TILE_SIDE) as usize).min(ROW - 1);
    tile(smallest(values))..=tile(largest(values))
}
