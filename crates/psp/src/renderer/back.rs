//! The part of the renderer that uses the GPU. It knows only the orders of the front.
//! See docs/design.md#front-and-back

use super::{
    Error,
    geometry::Geometry,
    order::{Order, Orders, TextureNumber, Work},
    passes::{self, Job, Passes},
    pipeline::Pipelines,
    sampling::{Decoded, Sampling},
    screen_image::ScreenImage,
    target_list::Number,
    targets::Targets,
    waiting::Waiting,
};
use gpu::KeptUpload;
use sdl3::gpu::Device;
use std::{collections::HashMap, rc::Rc};

pub struct Back {
    pipelines: Pipelines,
    pub(super) passes: Passes,
    pub(super) targets: Targets,
    textures: HashMap<TextureNumber, Rc<Decoded>>,
    pub(super) texture_upload: KeptUpload,
    pub(super) waiting: Waiting,
    pub(super) screen: Rc<ScreenImage>,
    /// The last field, so the device is still there when the other fields release their parts.
    device: Device,
}

impl Back {
    pub fn new(device: Device, geometry: Geometry, pipelines: Pipelines) -> Result<Self, Error> {
        Ok(Self {
            pipelines,
            passes: Passes::new(&device, geometry)?,
            targets: Targets::default(),
            textures: HashMap::new(),
            texture_upload: KeptUpload::default(),
            waiting: Waiting::new(),
            screen: Rc::default(),
            device,
        })
    }

    /// Makes the programs for the GPU too. The renderer shows its pictures in this image.
    pub fn with_screen(device: Device, screen: Rc<ScreenImage>) -> Result<Self, Error> {
        let geometry = Geometry::new(&device)?;
        let pipelines = Pipelines::new(&device)?;
        let back = Self::new(device, geometry, pipelines)?;
        Ok(Self { screen, ..back })
    }

    fn draw(&mut self, work: Work) -> Result<(), Error> {
        let sampling = self.sampling(&work)?;
        let steps = work.steps.into_iter();
        let steps = steps
            .map(|(key, rules)| Ok((self.pipelines.get(&self.device, key)?, rules)))
            .collect::<Result<_, Error>>()?;
        if !self.waiting.has_space(&work.shapes, &sampling) {
            self.draw_waiting()?;
        }
        let reads_old_colors = work.old_colors.are_necessary(sampling.is_opaque());
        self.waiting.add(Job {
            shape_size: work.shape_size,
            shapes: work.shapes,
            steps,
            sampling,
            area: work.area,
            stride: work.stride,
            reads_old_colors,
            has_depth: work.has_depth,
        });
        Ok(())
    }

    fn sampling(&self, work: &Work) -> Result<Sampling, Error> {
        let Some(number) = work.texture else {
            return Ok(Sampling {
                texture: None,
                settings: work.settings,
            });
        };
        let texture = self.textures.get(&number).ok_or(Error::NoImage)?;
        Ok(Sampling {
            settings: work.settings.with_places(texture),
            texture: Some(texture.clone()),
        })
    }

    fn draw_waiting(&mut self) -> Result<(), Error> {
        let jobs = self.waiting.take();
        self.passes.draw(&self.device, &jobs, &mut self.targets)
    }

    /// The waiting draws change only the last targets.
    fn complete(&mut self, number: Number) -> Result<(), Error> {
        if self.targets.kept.is_selected(number) {
            self.draw_waiting()?;
        }
        Ok(())
    }

    /// Does not wait for the GPU. The window uses the same device, so its commands come later.
    fn show(&mut self, number: Number) -> Result<(), Error> {
        self.complete(number)?;
        let image = self.targets.kept.color_with(number).ok_or(Error::NoImage)?;
        passes::submit(&self.device, |command| {
            self.screen.copy(&self.device, command, image)
        })
    }
}

impl Orders for Back {
    fn send(&mut self, order: Order) -> Result<(), Error> {
        match order {
            Order::AddTexture(number, contents) => {
                let texture = Decoded::new(&self.device, &mut self.texture_upload, &contents)?;
                self.textures.insert(number, Rc::new(texture));
            }
            Order::ForgetTexture(number) => {
                self.textures.remove(&number);
            }
            Order::AddTarget(number, place, bytes) => {
                let kept = &mut self.targets.kept;
                kept.add(&self.device, number, place, &bytes)?;
            }
            Order::SelectTargets(color, depth) => {
                self.draw_waiting()?;
                self.targets.kept.select(color, depth);
            }
            Order::Draw(work) => self.draw(*work)?,
            Order::Show(number) => self.show(number)?,
        }
        Ok(())
    }

    fn take_target(&mut self, number: Number) -> Result<Vec<u8>, Error> {
        self.complete(number)?;
        self.targets.kept.take(number)
    }
}
