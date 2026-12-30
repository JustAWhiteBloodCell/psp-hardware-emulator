//! What the front of the renderer gives to its back. An order has no reference to the memory of the
//! PSP, so the back can do it later. See docs/design.md#front-and-back

use super::{
    Error,
    opaque::OldColors,
    passes::Shapes,
    pipeline::Key,
    rules::Rules,
    sampling::Settings,
    target_list::{Number, Place},
    texture::Contents,
    waiting,
};
use psp_core::graphics_engine::state::Area;
use std::sync::Arc;

pub enum Order {
    AddTexture(TextureNumber, Arc<Vec<Contents<'static>>>),
    /// No later draw uses the texture.
    ForgetTexture(TextureNumber),
    /// The bytes are from the memory.
    AddTarget(Number, Place, Vec<u8>),
    /// See `Step::Select`.
    SelectTargets(Number, Option<Number>),
    Draw(Box<Work>),
    /// Copies the color buffer to the screen image.
    Show(Number),
}

impl Order {
    /// Approximately, for the limit of the queue.
    pub fn bytes(&self) -> usize {
        match self {
            Self::AddTexture(_, contents) => contents.iter().map(Contents::size).sum(),
            Self::AddTarget(_, _, bytes) => bytes.len(),
            Self::Draw(work) => size_of::<Work>() + waiting::largest_size(&work.shapes),
            Self::ForgetTexture(_) | Self::SelectTargets(..) | Self::Show(_) => 0,
        }
    }
}

/// The name of a decoded texture. No later texture gets the same number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureNumber(pub u64);

/// One draw after all work that needs the memory and the state of the PSP.
pub struct Work {
    pub shapes: Shapes,
    /// The number of triangles in each shape.
    pub shape_size: usize,
    pub steps: Vec<(Key, Rules)>,
    pub texture: Option<TextureNumber>,
    /// Without the places of the levels, because the back decodes the texture.
    pub settings: Settings,
    pub area: Area,
    /// The stride of the color buffer.
    pub stride: u32,
    pub old_colors: OldColors,
    pub has_depth: bool,
}

/// The way to the back.
pub trait Orders {
    fn send(&mut self, order: Order) -> Result<(), Error>;

    /// Waits for all orders before this one. Releases the image, and gives its bytes for the
    /// memory.
    fn take_target(&mut self, number: Number) -> Result<Vec<u8>, Error>;
}
