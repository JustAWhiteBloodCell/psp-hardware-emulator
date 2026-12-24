//! The state that the commands set. See docs/hardware/graphics-engine.md#state.
//!
//! The state does not draw. A renderer reads it through these functions.

mod copy;
mod geometry;
mod light;
mod pixel;
mod texture;

pub use copy::{Copy, CopyArea};
pub use geometry::{Area, Patch, VertexType, Viewport};
pub use light::{Light, Material};
pub use pixel::{Blend, Clear, ColorBuffer, Comparison, DepthBuffer, Fog, Test};
pub use texture::{Palette, Texture, TextureLevel, TextureMapping};

#[derive(Default)]
pub struct State;
