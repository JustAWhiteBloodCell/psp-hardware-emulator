//! The state that the commands set. See docs/hardware/graphics-engine.md#state.
//!
//! The state does not draw. A renderer reads it through these functions.

mod copy;
mod geometry;
mod light;
mod matrices;
mod pixel;
mod single_vertex;
mod texture;

pub use copy::{Copy, CopyArea};
pub use geometry::{Area, Patch, VertexType, Viewport};
pub use light::{Light, Material};
pub use pixel::{Blend, Clear, ColorBuffer, Comparison, DepthBuffer, Fog, Test};
pub(in crate::graphics_engine) use texture::palette_load_size;
pub use texture::{Palette, Texture, TextureLevel, TextureMapping};

use super::command::{self, Command};
use crate::{
    address::PhysAddr,
    saved_state::{Section, StateError, Value},
    screen::PixelFormat,
};
use matrices::Matrices;

const COMMANDS: u32 = 0x800;
const MATRICES: u32 = 0xC00;
const PALETTE_SIZE: usize = 1024;

/// The last command of each number, and the matrices.
#[derive(Clone)]
pub struct State {
    commands: [u32; 256],
    matrices: Matrices,
    palette: [u8; PALETTE_SIZE],
}

impl Default for State {
    fn default() -> Self {
        Self {
            commands: std::array::from_fn(|number| (number as u32) << 24),
            matrices: Matrices::default(),
            palette: [0; PALETTE_SIZE],
        }
    }
}

impl State {
    /// Returns true if this has an effect on a vertex that the GE read before.
    pub(super) fn set(&mut self, command: Command) -> bool {
        let old = std::mem::replace(&mut self.commands[usize::from(command.number())], command.0);
        let has_vertex_type = command.number() == command::VERTEX_TYPE;
        let stays_through = has_vertex_type && old & command.0 & command::THROUGH != 0;
        old != command.0 && !stays_through && !command.is_part_of_single_vertex()
    }

    /// Returns false if this is not a command for a matrix.
    pub(super) fn set_matrix(&mut self, command: Command) -> bool {
        self.matrices.set(command, &mut self.commands)
    }

    /// The registers that show the commands and the matrices.
    pub(super) fn register(&self, offset: u32) -> Option<u32> {
        if let Some(offset) = offset.checked_sub(MATRICES) {
            return self.matrices.register(offset as usize / 4);
        }
        let offset = offset.checked_sub(COMMANDS)?;
        Some(self.commands[offset as usize / 4])
    }

    pub(super) fn state_of_matrix_registers(
        &mut self,
        section: &mut Section<'_>,
    ) -> Result<(), StateError> {
        self.matrices.state_of_registers(section)
    }

    /// For a state from before these registers were separate.
    pub(super) fn show_matrices(&mut self) {
        self.matrices.show_values(&mut self.commands);
    }

    fn argument(&self, number: u8) -> u32 {
        Command(self.commands[usize::from(number)]).argument()
    }

    pub(super) fn bits(&self, number: u8, first: u32, count: u32) -> u32 {
        self.argument(number) >> first & ((1 << count) - 1)
    }

    fn flag(&self, number: u8) -> bool {
        self.bits(number, 0, 1) != 0
    }

    fn float(&self, number: u8) -> f32 {
        float(self.argument(number))
    }

    /// The values of commands with subsequent numbers.
    fn floats<const N: usize>(&self, first: u8) -> [f32; N] {
        std::array::from_fn(|index| self.float(first + index as u8))
    }

    /// Two numbers of 10 bits. The first one is X or a width.
    fn pair(&self, number: u8) -> (u32, u32) {
        (self.bits(number, 0, 10), self.bits(number, 10, 10))
    }

    /// One command has the low 24 bits, and a different one has bits 24 to 27.
    fn address(&self, low: u8, high: u8) -> PhysAddr {
        PhysAddr(self.bits(high, 16, 4) << 24 | self.argument(low) & !0xF)
    }

    fn color_with_alpha(&self, color: u8, alpha: u8) -> u32 {
        self.bits(alpha, 0, 8) << 24 | self.argument(color)
    }

    fn pixel_format(&self, number: u8) -> PixelFormat {
        match self.bits(number, 0, 2) {
            0 => PixelFormat::Rgb565,
            1 => PixelFormat::Rgba5551,
            2 => PixelFormat::Rgba4444,
            _ => PixelFormat::Rgba8888,
        }
    }
}

/// The GE does not have the lowest 8 bits of an `f32`.
fn float(argument: u32) -> f32 {
    f32::from_bits(argument << 8)
}

impl Value for State {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            commands,
            matrices,
            palette,
        } = self;
        section.value(commands)?;
        let has_number = |(number, command): (usize, &u32)| *command >> 24 == number as u32;
        let is_correct = commands.iter().enumerate().all(has_number);
        section.check(is_correct, "the number of a command")?;
        matrices.state_of_values(section)?;
        section.value(palette)
    }
}
