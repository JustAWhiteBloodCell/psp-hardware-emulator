//! Which color buffers and depth buffers the GPU has. It has no image and does not use the GPU.
//! See docs/design.md#kept-targets

use super::{
    depth_target::DepthPlace,
    target::{ColorPlace, Part},
};
use psp_core::{
    closed_memory::have_common_byte,
    graphics_engine::state::{ColorBuffer, DepthBuffer},
};
use std::ops::Range;

/// Of each kind. We selected this number ourselves.
const MOST_TARGETS: usize = 8;

/// The buffers of one draw.
#[derive(Clone, Copy)]
pub struct Wanted {
    pub color: ColorBuffer,
    pub depth: Option<DepthBuffer>,
    pub part: Part,
}

/// The name of an image. No later image gets the same number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Number(pub u64);

/// Where the pixels of an image are in the memory.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    Color(ColorPlace),
    Depth(DepthPlace),
}

/// What the renderer must do before a draw, in this sequence.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    /// Copy the pixels to the memory, and release the image.
    Write(Number, Place),
    /// Make an image from the memory.
    Read(Number, Place),
    /// All later draws use these images. Without depths, the last ones stay.
    Select(Number, Option<Number>),
}

/// The memory does not have the new pixels. Two targets have no common byte, but the colors and the
/// depths of the last draw can have one.
#[derive(Default)]
pub struct TargetList {
    /// The last one had the latest use.
    colors: Vec<(Number, ColorPlace)>,
    depths: Vec<(Number, DepthPlace)>,
    /// The images of the last `Step::Select`. The list possibly does not have them now.
    selected: (Option<Number>, Option<Number>),
    last: u64,
}

impl Wanted {
    fn color(self) -> ColorPlace {
        ColorPlace {
            buffer: self.color,
            part: self.part,
        }
    }
}

impl TargetList {
    /// The color buffer with this part. It gives nothing if some depths are newer than a part of the
    /// colors.
    pub fn displayed(&self, place: ColorPlace) -> Option<Number> {
        let area = place.addresses();
        let mut depths = self.depths.iter();
        if depths.any(|(_, depths)| have_common_byte(&depths.addresses(), &area)) {
            return None;
        }
        let mut colors = self.colors.iter();
        let (number, _) = colors.find(|(_, color)| color.contains(place))?;
        Some(*number)
    }

    /// Makes these buffers the last ones. It gives no step if the last draw had the same ones.
    pub fn select(&mut self, wanted: Wanted) -> Vec<Step> {
        if self.are_selected(wanted) {
            return Vec::new();
        }
        let mut steps = Vec::new();
        while let Some(area) = self.conflict(wanted) {
            steps.extend(self.write(&area));
        }
        let color = self.select_color(wanted, &mut steps);
        let depth = self.wanted_depth(wanted);
        let depth = depth.map(|depth| self.select_depth(depth, &mut steps));
        steps.push(Step::Select(color, depth));
        self.selected = (Some(color), depth.or(self.selected.1));
        steps
    }

    fn select_color(&mut self, wanted: Wanted, steps: &mut Vec<Step>) -> Number {
        let color = if let Some(at) = self.find_color(wanted) {
            self.colors.remove(at)
        } else {
            if self.colors.len() == MOST_TARGETS {
                steps.extend(self.write(&self.colors[0].1.addresses()));
            }
            let (number, place) = (self.new_number(), wanted.color());
            steps.push(Step::Read(number, Place::Color(place)));
            (number, place)
        };
        self.colors.push(color);
        color.0
    }

    fn select_depth(&mut self, place: DepthPlace, steps: &mut Vec<Step>) -> Number {
        let depth = if let Some(at) = self.find_depth(place) {
            self.depths.remove(at)
        } else {
            if self.depths.len() == MOST_TARGETS {
                steps.extend(self.write(&self.depths[0].1.addresses()));
            }
            let number = self.new_number();
            steps.push(Step::Read(number, Place::Depth(place)));
            (number, place)
        };
        self.depths.push(depth);
        depth.0
    }

    fn new_number(&mut self) -> Number {
        self.last += 1;
        Number(self.last)
    }

    fn are_selected(&self, wanted: Wanted) -> bool {
        let (last_color, last_depth) = self.selected;
        let color = self.find_color(wanted).map(|at| self.colors[at].0);
        let has_depth = |depth| {
            let depth = self.find_depth(depth).map(|at| self.depths[at].0);
            depth.is_some() && depth == last_depth
        };
        color.is_some()
            && color == last_color
            && self.wanted_depth(wanted).is_none_or(has_depth)
            && self.conflict(wanted).is_none()
    }

    fn find_color(&self, wanted: Wanted) -> Option<usize> {
        let mut colors = self.colors.iter();
        colors.position(|(_, place)| place.contains(wanted.color()))
    }

    fn find_depth(&self, wanted: DepthPlace) -> Option<usize> {
        let mut depths = self.depths.iter();
        depths.position(|(_, place)| place.contains(wanted))
    }

    /// The two images of a render pass must have the same size.
    fn wanted_depth(&self, wanted: Wanted) -> Option<DepthPlace> {
        let color = self
            .find_color(wanted)
            .map_or(wanted.color(), |at| self.colors[at].1);
        Some(DepthPlace {
            buffer: wanted.depth?,
            part: wanted.part,
            image_size: color.image_size(),
        })
    }

    /// The area of a target that must go to the memory before the draw, because the draw needs a
    /// different target with one of its bytes.
    fn conflict(&self, wanted: Wanted) -> Option<Range<u64>> {
        let depth = self.wanted_depth(wanted);
        let depth_area = depth.map(DepthPlace::addresses);
        let depth = depth.and_then(|depth| self.find_depth(depth));
        let color_area = wanted.color().addresses();
        let color = self.find_color(wanted);
        // The two targets stay if the last draw also had both of them.
        let is_pair = color.is_some() && depth.is_some();
        let shares = |target: &Range<u64>, is_color: bool, is_wanted: bool| {
            let with_colors = have_common_byte(target, &color_area);
            let with_depths = depth_area
                .as_ref()
                .is_some_and(|area| have_common_byte(target, area));
            let (same, other) = if is_color {
                (with_colors, with_depths)
            } else {
                (with_depths, with_colors)
            };
            same && !is_wanted || other && !(is_wanted && is_pair)
        };
        let colors = self.colors.iter().map(|(_, place)| place.addresses());
        let depths = self.depths.iter().map(|(_, place)| place.addresses());
        let mut conflicts = colors
            .enumerate()
            .filter(|(at, area)| shares(area, true, color == Some(*at)))
            .chain(
                depths
                    .enumerate()
                    .filter(|(at, area)| shares(area, false, depth == Some(*at))),
            );
        conflicts.next().map(|(_, area)| area)
    }

    /// This area, and the areas of all targets that must go to the memory with it.
    fn group(&self, area: &Range<u64>) -> Vec<Range<u64>> {
        let mut group = vec![area.clone()];
        let colors = self.colors.iter().map(|(_, place)| place.addresses());
        let depths = self.depths.iter().map(|(_, place)| place.addresses());
        let mut others: Vec<_> = colors.chain(depths).collect();
        while let Some(at) = others.iter().position(|other| touches(&group, other)) {
            group.push(others.swap_remove(at));
        }
        group
    }

    /// Forgets the targets with an address in this area, and gives a step for each one. If the
    /// colors and the depths of a draw have a common byte, the depths come last.
    pub fn write(&mut self, area: &Range<u64>) -> Vec<Step> {
        let group = self.group(area);
        let colors = self
            .colors
            .extract_if(.., |(_, place)| touches(&group, &place.addresses()))
            .map(|(number, place)| Step::Write(number, Place::Color(place)));
        let depths = self
            .depths
            .extract_if(.., |(_, place)| touches(&group, &place.addresses()))
            .map(|(number, place)| Step::Write(number, Place::Depth(place)));
        colors.chain(depths).collect()
    }
}

fn touches(group: &[Range<u64>], area: &Range<u64>) -> bool {
    group.iter().any(|other| have_common_byte(other, area))
}
