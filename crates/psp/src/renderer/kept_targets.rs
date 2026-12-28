//! The color buffers and depth buffers that the GPU has. See docs/design.md#kept-targets

use super::{
    Error,
    depth_target::{self, DepthTarget},
    target::{self, Part, Target},
};
use gpu::{Image, KeptDownload, KeptUpload};
use psp_core::{
    closed_memory::have_common_byte,
    graphics_engine::state::{ColorBuffer, DepthBuffer},
    memory::Memory,
};
use sdl3::gpu::Device;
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

/// The memory does not have the new pixels. Two targets have no common byte, but the colors and the
/// depths of the last draw can have one.
#[derive(Default)]
pub struct KeptTargets {
    /// The last one had the latest use.
    colors: Vec<Target>,
    depths: Vec<DepthTarget>,
    uploads: u64,
    write_backs: u64,
    color_upload: KeptUpload,
    depth_upload: KeptUpload,
    /// Each download waits for the GPU, so one buffer is sufficient.
    download: KeptDownload,
}

impl KeptTargets {
    /// The color buffer of the last draw.
    pub fn color(&self) -> Option<&Image> {
        self.colors.last().map(Target::image)
    }

    /// The depth buffer of the last draw that had one.
    pub fn depth(&self) -> Option<&Image> {
        self.depths.last().map(DepthTarget::image)
    }

    /// The color buffer with this part. It gives nothing if some depths are newer than a part of the
    /// colors. The last uses do not change, because the waiting draws need them.
    pub fn displayed(&self, buffer: ColorBuffer, part: Part) -> Option<&Image> {
        let area = target::addresses(buffer, part);
        let mut depths = self.depths.iter().map(DepthTarget::addresses);
        if depths.any(|depths| have_common_byte(&depths, &area)) {
            return None;
        }
        let mut colors = self.colors.iter();
        let color = colors.find(|target| target.contains(buffer, part))?;
        Some(color.image())
    }

    /// The last draw had the same buffers, so `select` changes nothing.
    pub fn are_selected(&self, wanted: Wanted) -> bool {
        let is_last = |found: Option<usize>, count| found.is_some_and(|at| at + 1 == count);
        is_last(self.find_color(wanted), self.colors.len())
            && (wanted.depth.is_none() || is_last(self.find_depth(wanted), self.depths.len()))
            && self.conflict(wanted).is_none()
    }

    /// Makes these buffers the last ones. It reads those that the GPU does not have.
    pub fn select(
        &mut self,
        device: &Device,
        wanted: Wanted,
        memory: &mut Memory,
    ) -> Result<(), Error> {
        while let Some(area) = self.conflict(wanted) {
            self.write(&area, memory)?;
        }
        let color = self.select_color(device, wanted, memory)?;
        self.colors.push(color);
        if let Some(buffer) = wanted.depth {
            let depth = self.select_depth(device, buffer, wanted, memory)?;
            self.depths.push(depth);
        }
        Ok(())
    }

    fn select_color(
        &mut self,
        device: &Device,
        wanted: Wanted,
        memory: &mut Memory,
    ) -> Result<Target, Error> {
        if let Some(at) = self.find_color(wanted) {
            return Ok(self.colors.remove(at));
        }
        if self.colors.len() == MOST_TARGETS {
            self.write(&self.colors[0].addresses(), memory)?;
        }
        self.uploads += 1;
        let kept = &mut self.color_upload;
        Target::read(device, kept, wanted.color, wanted.part, memory)
    }

    /// The colors must already be the last ones.
    fn select_depth(
        &mut self,
        device: &Device,
        buffer: DepthBuffer,
        wanted: Wanted,
        memory: &mut Memory,
    ) -> Result<DepthTarget, Error> {
        if let Some(at) = self.find_depth(wanted) {
            return Ok(self.depths.remove(at));
        }
        if self.depths.len() == MOST_TARGETS {
            self.write(&self.depths[0].addresses(), memory)?;
        }
        self.uploads += 1;
        let size = self.image_size(wanted);
        let kept = &mut self.depth_upload;
        DepthTarget::read(device, kept, buffer, wanted.part, size, memory)
    }

    fn find_color(&self, wanted: Wanted) -> Option<usize> {
        let mut colors = self.colors.iter();
        colors.position(|target| target.contains(wanted.color, wanted.part))
    }

    fn find_depth(&self, wanted: Wanted) -> Option<usize> {
        let buffer = wanted.depth?;
        let size = self.image_size(wanted);
        let mut depths = self.depths.iter();
        depths.position(|target| target.contains(buffer, wanted.part) && target.size() == size)
    }

    /// The two images of a render pass must have the same size.
    fn image_size(&self, wanted: Wanted) -> (u32, u32) {
        self.find_color(wanted)
            .map_or((wanted.color.stride, wanted.part.lines), |at| {
                let image = self.colors[at].image().texture();
                (image.width(), image.height())
            })
    }

    /// The area of a target that must go to the memory before the draw, because the draw needs a
    /// different target with one of its bytes.
    fn conflict(&self, wanted: Wanted) -> Option<Range<u64>> {
        let (color, depth) = (self.find_color(wanted), self.find_depth(wanted));
        let color_area = target::addresses(wanted.color, wanted.part);
        let depth_area = wanted
            .depth
            .map(|depth| depth_target::addresses(depth, wanted.part));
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
        let colors = self.colors.iter().map(Target::addresses).enumerate();
        let depths = self.depths.iter().map(DepthTarget::addresses).enumerate();
        let mut conflicts = colors
            .filter(|(at, area)| shares(area, true, color == Some(*at)))
            .chain(depths.filter(|(at, area)| shares(area, false, depth == Some(*at))));
        conflicts.next().map(|(_, area)| area)
    }

    /// This area, and the areas of all targets that must go to the memory with it.
    fn group(&self, area: &Range<u64>) -> Vec<Range<u64>> {
        let mut group = vec![area.clone()];
        let colors = self.colors.iter().map(Target::addresses);
        let targets = colors.chain(self.depths.iter().map(DepthTarget::addresses));
        let mut others: Vec<_> = targets.collect();
        while let Some(at) = others.iter().position(|other| touches(&group, other)) {
            group.push(others.swap_remove(at));
        }
        group
    }

    /// Tells if a write of this area needs the pixels of the last draw.
    pub fn need_last_draw(&self, area: &Range<u64>) -> bool {
        let group = self.group(area);
        let color = self.colors.last().map(Target::addresses);
        let depth = self.depths.last().map(DepthTarget::addresses);
        let mut last = color.into_iter().chain(depth);
        last.any(|target| touches(&group, &target))
    }

    /// Writes the targets with an address in this area to the memory, and forgets them. If the
    /// colors and the depths of a draw have a common byte, the depths come last.
    pub fn write(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Error> {
        let group = self.group(area);
        let is_in_group = |target: &mut Target| touches(&group, &target.addresses());
        for color in self.colors.extract_if(.., is_in_group) {
            color.write(&mut self.download, memory)?;
            self.write_backs += 1;
        }
        let is_in_group = |target: &mut DepthTarget| touches(&group, &target.addresses());
        for depth in self.depths.extract_if(.., is_in_group) {
            depth.write(&mut self.download, memory)?;
            self.write_backs += 1;
        }
        Ok(())
    }

    pub fn uploads(&self) -> u64 {
        self.uploads
    }

    pub fn write_backs(&self) -> u64 {
        self.write_backs
    }

    pub fn new_buffers(&self) -> u64 {
        self.color_upload.made() + self.depth_upload.made() + self.download.made()
    }
}

fn touches(group: &[Range<u64>], area: &Range<u64>) -> bool {
    group.iter().any(|other| have_common_byte(other, area))
}
