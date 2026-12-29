//! Finds the pieces that can share a render pass. See docs/design.md#shared-passes

use super::{
    groups::{Corners, is_one_point, overlap},
    pieces::Piece,
    tiles::Tiles,
};
use psp_core::graphics_engine::state::Area;

/// Pieces after each other for one render pass.
pub struct Share<'a> {
    pub pieces: &'a [Piece<'a>],
    /// The shaders read the colors of this area from before the pass.
    pub copy: Option<Area>,
}

/// The pass that gets more pieces now.
struct Pass {
    /// The number of its first piece.
    start: usize,
    /// The number of its first triangle.
    first_change: usize,
    copy: Option<Area>,
}

/// The triangles of the pieces until now, with the areas that limit them. Those at one point have no
/// pixels, so they are not here.
struct Changes {
    triangles: Vec<(Corners, Area)>,
    tiles: Tiles,
}

/// The shares have the sequence of the pieces.
pub fn shares<'a>(pieces: &'a [Piece<'a>]) -> Vec<Share<'a>> {
    let mut shares = Vec::new();
    let mut changes = Changes {
        triangles: Vec::new(),
        tiles: Tiles::new(),
    };
    let mut pass = Pass {
        start: 0,
        first_change: 0,
        copy: None,
    };
    for (index, piece) in pieces.iter().enumerate() {
        if index > pass.start && !changes.permit(piece, &pieces[index - 1], &pass) {
            shares.push(Share {
                pieces: &pieces[pass.start..index],
                copy: pass.copy,
            });
            pass = Pass {
                start: index,
                first_change: changes.triangles.len(),
                copy: None,
            };
        }
        changes.add(piece);
        pass.copy = match (pass.copy, piece.copy) {
            (Some(first), Some(second)) => Some(both(first, second)),
            (first, second) => first.or(second),
        };
    }
    if pass.start < pieces.len() {
        shares.push(Share {
            pieces: &pieces[pass.start..],
            copy: pass.copy,
        });
    }
    shares
}

impl Changes {
    /// A pass always has the same images. A piece that reads the old colors must not read a pixel
    /// that the pass changed.
    fn permit(&self, piece: &Piece<'_>, last: &Piece<'_>, pass: &Pass) -> bool {
        piece.job.has_depth == last.job.has_depth
            && (piece.copy.is_none() || !self.touch(piece, pass.first_change))
    }

    fn touch(&self, piece: &Piece<'_>, start: usize) -> bool {
        let range = (start, self.triangles.len());
        with_triangles(piece, |triangles| {
            let mut triangles = triangles.iter().filter(|triangle| !is_one_point(triangle));
            triangles.any(|triangle| {
                self.tiles.any(triangle, range, |other| {
                    let (other, area) = &self.triangles[other];
                    have_common_pixels(*area, piece.area) && overlap(triangle, other)
                })
            })
        })
    }

    fn add(&mut self, piece: &Piece<'_>) {
        with_triangles(piece, |triangles| self.add_triangles(triangles, piece.area));
    }

    fn add_triangles(&mut self, triangles: &[Corners], area: Area) {
        for triangle in triangles.iter().filter(|triangle| !is_one_point(triangle)) {
            self.tiles.add(self.triangles.len(), triangle);
            self.triangles.push((*triangle, area));
        }
    }
}

/// The triangles of the piece in the image. If the CPU does not know them, two triangles cover the
/// full area.
fn with_triangles<T>(piece: &Piece<'_>, use_them: impl FnOnce(&[Corners]) -> T) -> T {
    match piece.corners {
        Some(corners) => use_them(corners),
        None => use_them(&halves(piece.area)),
    }
}

fn halves(area: Area) -> [Corners; 2] {
    let [left, top] = [area.start.0, area.start.1].map(f64::from);
    let [right, bottom] = [area.end.0 + 1, area.end.1 + 1].map(f64::from);
    let (first, last) = ([right, top], [left, bottom]);
    [[[left, top], first, last], [first, last, [right, bottom]]]
}

fn have_common_pixels(first: Area, second: Area) -> bool {
    first.start.0 <= second.end.0
        && second.start.0 <= first.end.0
        && first.start.1 <= second.end.1
        && second.start.1 <= first.end.1
}

/// The smallest area that contains the two areas.
fn both(first: Area, second: Area) -> Area {
    Area {
        start: (
            first.start.0.min(second.start.0),
            first.start.1.min(second.start.1),
        ),
        end: (first.end.0.max(second.end.0), first.end.1.max(second.end.1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_at_one_point_is_not_a_change() {
        let mut changes = Changes {
            triangles: Vec::new(),
            tiles: Tiles::new(),
        };
        let area = Area {
            start: (0, 0),
            end: (479, 271),
        };
        let with_pixels = [[0.0, 0.0], [8.0, 0.0], [0.0, 8.0]];
        changes.add_triangles(&[[[5.0; 2]; 3], with_pixels, [[0.0; 2]; 3]], area);
        assert_eq!(changes.triangles, [(with_pixels, area)]);
    }
}
