//! Divides the jobs into pieces that the GPU can draw without a new copy of the colors.
//! See docs/design.md#old-colors

use super::{
    bands::Band,
    groups::{self, Corners, GroupSearch},
    passes::{Job, Shapes},
    read_back::needs_positions,
};
use psp_core::graphics_engine::state::Area;
use std::{iter, ops::Range};

/// Triangles of a job that the GPU can draw without a new copy of the colors.
pub struct Piece<'a> {
    pub job: &'a Job,
    /// The position in the triangles of all jobs.
    pub triangles: Range<usize>,
    pub band: Band,
    /// The piece changes only this area of the image.
    pub area: Area,
    /// The shader reads the colors of this area from before the piece.
    pub copy: Option<Area>,
    /// The triangles in the image, if the CPU knows them.
    pub corners: Option<&'a [Corners]>,
}

/// The flat triangles. In the buffer, they are before those of the models.
pub fn flat_corners(jobs: &[Job]) -> Vec<Corners> {
    let flat = jobs.iter().filter_map(|job| match &job.shapes {
        Shapes::Flat(triangles) => Some(triangles),
        Shapes::Model(_) => None,
    });
    flat.flatten().map(groups::corners).collect()
}

/// `flat` has the triangles from `flat_corners`. `positions` has those from `read_back.rs`, if the
/// renderer reads them.
pub fn pieces<'a>(
    jobs: &'a [Job],
    flat: &'a [Corners],
    mut positions: Option<&'a [Corners]>,
) -> Vec<Piece<'a>> {
    let (mut next_flat, mut next_model) = (0, flat.len());
    let mut search = GroupSearch::new();
    let mut pieces = Vec::new();
    for job in jobs {
        let (start, known) = match &job.shapes {
            Shapes::Flat(triangles) => {
                let known = &flat[next_flat..next_flat + triangles.len()];
                (&mut next_flat, Some(known))
            }
            Shapes::Model(_) => {
                let known = positions.as_mut().filter(|_| needs_positions(job));
                let known = known.and_then(|rest| rest.split_off(..job.shapes.count()));
                (&mut next_model, known)
            }
        };
        let groups = match known {
            Some(triangles) => known_groups(job, triangles, &mut search),
            None => unknown_groups(job),
        };
        pieces.extend(groups.into_iter().map(|group| {
            Piece {
                job,
                triangles: *start + group.triangles.start..*start + group.triangles.end,
                band: group.band,
                area: group.area,
                copy: job.reads_old_colors.then_some(group.area),
                // The triangles of the other bands move to a different place in the image.
                corners: known
                    .filter(|_| group.band.number == 0)
                    .map(|triangles| &triangles[group.triangles]),
            }
        }));
        *start += job.shapes.count();
    }
    pieces
}

struct Group {
    triangles: Range<usize>,
    band: Band,
    /// In the image.
    area: Area,
}

/// The groups with pixels.
fn known_groups(job: &Job, triangles: &[Corners], search: &mut GroupSearch) -> Vec<Group> {
    let add = |triangles: &[Corners], range: Range<usize>, band: Band| {
        let part = band.part(job.area)?;
        let area = groups::covered_area(&triangles[range.clone()], part)?;
        Some(Group {
            triangles: range,
            band,
            area: band.in_image(area),
        })
    };
    let mut result = Vec::new();
    let is_wide = |shape: &[Corners]| {
        let positions = shape.iter().flatten();
        job.is_wide() && positions.fold(0.0, |x: f64, corner| x.max(corner[0])) > job.stride.into()
    };
    let mut start = 0;
    for shapes in triangles
        .chunks(job.shape_size)
        .collect::<Vec<_>>()
        .chunk_by(|first, second| !is_wide(first) && !is_wide(second))
    {
        let end = start + shapes.iter().map(|shape| shape.len()).sum::<usize>();
        for band in Band::all(job.area, job.stride) {
            let ranges = if job.reads_old_colors && band.number == 0 {
                search.groups(&triangles[start..end])
            } else {
                iter::once(0..end - start).collect()
            };
            let ranges = ranges
                .into_iter()
                .map(|range| start + range.start..start + range.end);
            result.extend(ranges.filter_map(|range| add(triangles, range, band)));
        }
        start = end;
    }
    result
}

/// The CPU does not know the positions, so each shape of the model is a group with the full area. See
/// docs/design.md#old-colors
fn unknown_groups(job: &Job) -> Vec<Group> {
    let count = job.shapes.count();
    let size = if job.draws_in_groups() {
        job.shape_size
    } else {
        count.max(1)
    };
    let starts = (0..count).step_by(size);
    starts
        .flat_map(|start| {
            let bands = Band::all(job.area, job.stride);
            bands.filter_map(move |band| {
                let area = band.in_image(band.part(job.area)?);
                Some(Group {
                    triangles: start..(start + size).min(count),
                    band,
                    area,
                })
            })
        })
        .collect()
}
