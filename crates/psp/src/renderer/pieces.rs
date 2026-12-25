//! Divides the jobs into pieces that the GPU can draw without a new copy of the colors.
//! See docs/design.md#old-colors

use super::{
    geometry::RESULTS,
    groups::{self, Corners},
    passes::{Job, Shapes},
};
use psp_core::graphics_engine::state::Area;
use std::{iter, ops::Range};

/// Triangles of a job that the GPU can draw without a new copy of the colors.
pub struct Piece<'a> {
    pub job: &'a Job,
    /// The position in the triangles of all jobs.
    pub triangles: Range<usize>,
    /// The shader reads the colors of this area from before the piece.
    pub copy: Option<Area>,
}

/// The buffer has the flat triangles first and then the models.
pub fn pieces(jobs: &[Job]) -> Vec<Piece<'_>> {
    let flat = jobs.iter().filter_map(|job| match &job.shapes {
        Shapes::Flat(triangles) => Some(triangles.len()),
        Shapes::Model(_) => None,
    });
    let (mut next_flat, mut next_model) = (0, flat.sum());
    let mut pieces = Vec::new();
    for job in jobs {
        let (start, groups) = match &job.shapes {
            Shapes::Flat(triangles) => {
                let triangles: Vec<Corners> = triangles.iter().map(groups::corners).collect();
                (&mut next_flat, known_groups(job, &triangles))
            }
            Shapes::Model(_) => (&mut next_model, model_groups(job)),
        };
        pieces.extend(groups.into_iter().map(|(group, area)| Piece {
            job,
            triangles: *start + group.start..*start + group.end,
            copy: job.reads_old_colors.then_some(area),
        }));
        *start += job.shapes.count();
    }
    pieces
}

/// The groups with pixels, and the area of each one.
fn known_groups(job: &Job, triangles: &[Corners]) -> Vec<(Range<usize>, Area)> {
    let groups = if job.reads_old_colors {
        groups::groups(triangles)
    } else {
        iter::once(0..triangles.len()).collect()
    };
    let groups = groups.into_iter();
    groups
        .filter_map(|group| {
            let area = groups::covered_area(&triangles[group.clone()], job.area)?;
            Some((group, area))
        })
        .collect()
}

/// The CPU does not know the positions, so each triangle of the model is a group with the full
/// area. See docs/design.md#old-colors
fn model_groups(job: &Job) -> Vec<(Range<usize>, Area)> {
    let size = if job.reads_old_colors {
        RESULTS as usize
    } else {
        job.shapes.count().max(1)
    };
    let starts = (0..job.shapes.count()).step_by(size);
    starts
        .map(|start| (start..start + size, job.area))
        .collect()
}
