//! The part of the renderer that knows the PSP. It reads the state and the memory, and finds all
//! faults of the PSP program. It does not use the GPU. See docs/design.md#front-and-back

use super::{
    Error,
    decoded_textures::DecodedTextures,
    depth_target::Depths,
    geometry::Model,
    opaque::OldColors,
    order::{Order, Orders, TextureNumber, Work},
    passes::Shapes,
    sampling::{self, Settings},
    shapes, steps, switches,
    target::{ColorPlace, Part},
    target_list::{Place, Step, TargetList, Wanted},
    waiting,
};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Shape},
        state::{Area, ColorBuffer, State},
    },
    memory::Memory,
    scanout::Framebuffer,
    screen::{HEIGHT, WIDTH},
};
use std::{ops::Range, rc::Rc, sync::Arc};

/// In bytes. See docs/design.md#decoded-textures.
const MOST_DECODED: usize = 64 << 20;

pub struct Front {
    targets: TargetList,
    textures: DecodedTextures<TextureNumber>,
    /// The bytes of the largest buffer on the GPU.
    pub largest_buffer: usize,
}

impl Front {
    pub fn new() -> Self {
        Self {
            targets: TargetList::default(),
            textures: DecodedTextures::new(MOST_DECODED),
            largest_buffer: waiting::LARGEST_BUFFER,
        }
    }

    /// All textures that the back decoded or will decode.
    pub fn decoded_textures(&self) -> u64 {
        self.textures.count()
    }

    pub fn draw(
        &mut self,
        draw: &Draw<'_>,
        state: &State,
        memory: &mut Memory,
        orders: &mut impl Orders,
    ) -> Result<(), Error> {
        switches::examine(draw, state)?;
        switches::examine_surface(draw, state)?;
        let (shapes, shape_size) = shapes(draw, state)?;
        // An incomplete shape does not need its texture.
        if shapes.is_empty() {
            return Ok(());
        }
        let (texture, settings) = self.texture(state, memory, orders)?;
        let steps = steps::steps(switches::primitive(draw, state), state);
        let area = switches::drawing_area(state)?;
        if let Some(area) = area.filter(|_| !steps.is_empty()) {
            let steps_before = self.targets.select(wanted(state, area)?);
            follow(steps_before, memory, orders)?;
            waiting::examine_size(&shapes, self.largest_buffer)?;
            orders.send(Order::Draw(Box::new(Work {
                shapes,
                shape_size,
                steps: steps.into_iter().map(|it| (it.key, it.rules)).collect(),
                texture,
                settings,
                area,
                stride: state.color_buffer().stride,
                old_colors: OldColors::new(draw, state),
                has_depth: switches::depth(state).is_some(),
            })))?;
        }
        // The draw can use a texture that has no more space.
        for texture in self.textures.take_removed() {
            orders.send(Order::ForgetTexture(*texture))?;
        }
        Ok(())
    }

    fn texture(
        &mut self,
        state: &State,
        memory: &Memory,
        orders: &mut impl Orders,
    ) -> Result<(Option<TextureNumber>, Settings), Error> {
        let Some(texture) = state.texture().filter(|_| state.clear().is_none()) else {
            return Ok((None, Settings::default()));
        };
        let contents = sampling::read_levels(&texture, state, memory)?;
        let next = TextureNumber(self.textures.count());
        let number: Rc<_> = self.textures.get(contents, |contents| {
            orders.send(Order::AddTexture(next, Arc::clone(contents)))?;
            Ok::<_, Error>((next, sampling::image_bytes(contents)))
        })?;
        let has_perspective = !state.vertex_type().is_through;
        Ok((Some(*number), Settings::new(&texture, has_perspective)))
    }

    pub fn write_back(
        &mut self,
        area: &Range<u64>,
        memory: &mut Memory,
        orders: &mut impl Orders,
    ) -> Result<(), Error> {
        follow(self.targets.write(area), memory, orders)
    }

    /// Does not wait for the back.
    pub fn show(&self, picture: &Framebuffer, orders: &mut impl Orders) -> Result<bool, Error> {
        let place = ColorPlace {
            buffer: ColorBuffer {
                address: picture.address,
                stride: picture.stride as u32,
                format: picture.format,
            },
            part: Part {
                lines: HEIGHT as u32,
                last_line: WIDTH as u32,
            },
        };
        let number = self.targets.displayed(place);
        let Some(number) = number.filter(|_| picture.stride >= WIDTH) else {
            return Ok(false);
        };
        orders.send(Order::Show(number))?;
        Ok(true)
    }
}

/// Also gives the number of triangles in each shape.
fn shapes(draw: &Draw<'_>, state: &State) -> Result<(Shapes, usize), Fault> {
    let is_through = state.vertex_type().is_through;
    let is_flat = is_through || matches!(draw.shape, Shape::Screen(_));
    Ok(match draw.shape {
        Shape::Primitive(primitive) | Shape::Screen(primitive) if is_flat => {
            let is_smooth = state.has_smooth_shading();
            let triangles = shapes::triangles(primitive, draw.vertices, is_smooth);
            (Shapes::Flat(triangles), shapes::size(primitive))
        }
        Shape::Primitive(_) | Shape::Screen(_) | Shape::Surface(_) => {
            let model = Model::new(draw, state)?;
            let size = model.shape_size();
            (Shapes::Model(Box::new(model)), size)
        }
    })
}

fn wanted(state: &State, area: Area) -> Result<Wanted, Fault> {
    let color = state.color_buffer();
    let lines_after = area.end.0 / color.stride;
    let part = Part {
        lines: area.end.1 + 1 + lines_after,
        last_line: if lines_after == 0 {
            area.end.0 + 1
        } else {
            color.stride
        },
    };
    let depth = switches::depth(state)
        .map(|_| Depths::new(state, area, part))
        .transpose()?;
    Ok(Wanted { color, depth, part })
}

fn follow(steps: Vec<Step>, memory: &mut Memory, orders: &mut impl Orders) -> Result<(), Error> {
    for step in steps {
        match step {
            Step::Write(number, place) => {
                place.write(&orders.take_target(number)?, memory)?;
            }
            Step::Read(number, place) => {
                let (width, height) = place.image_size();
                gpu::examine_size(width, height)?;
                orders.send(Order::AddTarget(number, place, place.read(memory)?))?;
            }
            Step::Select(color, depth) => orders.send(Order::SelectTargets(color, depth))?,
        }
    }
    Ok(())
}

impl Place {
    fn read(self, memory: &Memory) -> Result<Vec<u8>, Fault> {
        match self {
            Self::Color(place) => place.read(memory),
            Self::Depth(place) => place.read(memory),
        }
    }

    fn write(self, bytes: &[u8], memory: &mut Memory) -> Result<(), Fault> {
        match self {
            Self::Color(place) => place.write(bytes, memory),
            Self::Depth(place) => place.write(bytes, memory),
        }
    }

    fn image_size(self) -> (u32, u32) {
        match self {
            Self::Color(place) => place.image_size(),
            Self::Depth(place) => place.image_size,
        }
    }
}
