//! The state that the commands set. See docs/hardware/graphics-engine.md#state.
//!
//! The state does not draw. A renderer reads it through these functions.

mod copy;
mod geometry;
mod light;
mod pixel;
mod single_vertex;
mod texture;

pub use copy::{Copy, CopyArea};
pub use geometry::{Area, Patch, VertexType, Viewport};
pub use light::{Light, Material};
pub use pixel::{Blend, Clear, ColorBuffer, Comparison, DepthBuffer, Fog, Test};
pub(in crate::graphics_engine) use texture::palette_load_size;
pub use texture::{Palette, Texture, TextureLevel, TextureMapping};

use super::{
    command::{self, Command},
    unsupported,
};
use crate::{
    address::PhysAddr,
    fault::Fault,
    saved_state::{Section, StateError, Value},
    screen::PixelFormat,
};

const COMMANDS: u32 = 0x800;
const MATRICES: u32 = 0xC00;
const MATRIX_VALUES: usize = 148;
const PALETTE_SIZE: usize = 1024;

/// The location of a matrix in the matrix registers.
struct Matrix {
    select: u8,
    first: usize,
    count: u32,
}

const BONE: Matrix = matrix(command::BONE_MATRIX, 0, 96);
const WORLD: Matrix = matrix(command::WORLD_MATRIX, 96, 12);
const VIEW: Matrix = matrix(command::VIEW_MATRIX, 108, 12);
const PROJECTION: Matrix = matrix(command::PROJECTION_MATRIX, 120, 16);
const TEXTURE: Matrix = matrix(command::TEXTURE_MATRIX, 136, 12);

const fn matrix(select: u8, first: usize, count: u32) -> Matrix {
    Matrix {
        select,
        first,
        count,
    }
}

/// The last command of each number, and the matrices.
#[derive(Clone)]
pub struct State {
    commands: [u32; 256],
    matrices: [u32; MATRIX_VALUES],
    palette: [u8; PALETTE_SIZE],
}

impl Default for State {
    fn default() -> Self {
        Self {
            commands: std::array::from_fn(|number| (number as u32) << 24),
            matrices: [0; MATRIX_VALUES],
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
    pub(super) fn set_matrix(&mut self, command: Command) -> Result<bool, Fault> {
        for matrix in [BONE, WORLD, VIEW, PROJECTION, TEXTURE] {
            if command.number() == matrix.select {
                return Ok(true);
            }
            if command.number() == matrix.select + 1 {
                self.set_matrix_value(&matrix, command)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The command that selects a value then selects the next one.
    fn set_matrix_value(&mut self, matrix: &Matrix, command: Command) -> Result<(), Fault> {
        let index = self.argument(matrix.select);
        if index >= matrix.count {
            return Err(unsupported("the matrix index", index));
        }
        self.matrices[matrix.first + index as usize] = command.argument();
        self.commands[usize::from(matrix.select)] += 1;
        Ok(())
    }

    /// The registers that show the commands and the matrices.
    pub(super) fn register(&self, offset: u32) -> Option<u32> {
        if let Some(offset) = offset.checked_sub(MATRICES) {
            return self.matrices.get(offset as usize / 4).copied();
        }
        let offset = offset.checked_sub(COMMANDS)?;
        Some(self.commands[offset as usize / 4])
    }

    fn matrix<const N: usize>(&self, first: usize) -> [f32; N] {
        std::array::from_fn(|index| float(self.matrices[first + index]))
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
        section.value(matrices)?;
        section.value(palette)
    }
}
