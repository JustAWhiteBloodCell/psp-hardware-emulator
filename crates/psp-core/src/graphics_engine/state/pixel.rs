//! The buffers, and the tests and changes for each pixel.

use super::State;
use crate::{address::PhysAddr, graphics_engine::command, screen::PixelFormat};

const GRAPHICS_MEMORY: u32 = 0x0400_0000;

/// The stride is in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorBuffer {
    pub address: PhysAddr,
    pub stride: u32,
    pub format: PixelFormat,
}

/// The stride is in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthBuffer {
    pub address: PhysAddr,
    pub stride: u32,
}

/// The buffers that the clear mode writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear {
    pub color: bool,
    pub alpha: bool,
    pub depth: bool,
}

/// The condition to draw a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Comparison {
    Never,
    Always,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Test {
    pub comparison: Comparison,
    pub reference: u32,
    pub mask: u32,
}

/// The numbers are in docs/hardware/graphics-engine.md#blending.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blend {
    pub source: u32,
    pub destination: u32,
    pub operation: u32,
    pub fixed_source: u32,
    pub fixed_destination: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub end: f32,
    pub slope: f32,
    pub color: u32,
}

/// A function returns `None` when its part of the GE is off.
impl State {
    pub fn color_buffer(&self) -> ColorBuffer {
        ColorBuffer {
            address: self.buffer_address(command::COLOR_BUFFER),
            stride: self.buffer_stride(command::COLOR_BUFFER_STRIDE),
            format: self.pixel_format(command::PIXEL_FORMAT),
        }
    }

    pub fn depth_buffer(&self) -> DepthBuffer {
        DepthBuffer {
            address: self.buffer_address(command::DEPTH_BUFFER),
            stride: self.buffer_stride(command::DEPTH_BUFFER_STRIDE),
        }
    }

    pub fn clear(&self) -> Option<Clear> {
        let writes = |bit| self.bits(command::CLEAR_MODE, bit, 1) != 0;
        self.flag(command::CLEAR_MODE).then(|| Clear {
            color: writes(8),
            alpha: writes(9),
            depth: writes(10),
        })
    }

    pub fn alpha_test(&self) -> Option<Test> {
        self.flag(command::ALPHA_TEST_ON)
            .then(|| self.test(command::ALPHA_TEST))
    }

    pub fn color_test(&self) -> Option<Test> {
        self.flag(command::COLOR_TEST_ON).then(|| Test {
            comparison: comparison(self.bits(command::COLOR_TEST, 0, 2)),
            reference: self.argument(command::COLOR_REFERENCE),
            mask: self.argument(command::COLOR_TEST_MASK),
        })
    }

    pub fn stencil_test(&self) -> Option<Test> {
        self.flag(command::STENCIL_TEST_ON)
            .then(|| self.test(command::STENCIL_TEST))
    }

    /// The operations after a stencil failure, a depth failure and a pass.
    pub fn stencil_operations(&self) -> [u32; 3] {
        [0, 8, 16].map(|first| self.bits(command::STENCIL_OPERATIONS, first, 3))
    }

    pub fn depth_test(&self) -> Option<Comparison> {
        self.flag(command::DEPTH_TEST_ON)
            .then(|| comparison(self.bits(command::DEPTH_TEST, 0, 3)))
    }

    pub fn writes_depth(&self) -> bool {
        !self.flag(command::DEPTH_WRITE_OFF)
    }

    /// The GE does not change the bits that are 1. Alpha is in the highest byte.
    pub fn write_mask(&self) -> u32 {
        self.color_with_alpha(command::COLOR_MASK, command::ALPHA_MASK)
    }

    pub fn blend(&self) -> Option<Blend> {
        self.flag(command::BLEND_ON).then(|| Blend {
            source: self.bits(command::BLEND, 0, 4),
            destination: self.bits(command::BLEND, 4, 4),
            operation: self.bits(command::BLEND, 8, 3),
            fixed_source: self.argument(command::BLEND_FIXED_SOURCE),
            fixed_destination: self.argument(command::BLEND_FIXED_DESTINATION),
        })
    }

    pub fn logic_operation(&self) -> Option<u32> {
        self.flag(command::LOGIC_ON)
            .then(|| self.bits(command::LOGIC, 0, 4))
    }

    pub fn fog(&self) -> Option<Fog> {
        self.flag(command::FOG_ON).then(|| Fog {
            end: self.float(command::FOG_END),
            slope: self.float(command::FOG_SLOPE),
            color: self.argument(command::FOG_COLOR),
        })
    }

    /// The rows of the matrix. Each value is -8 to 7.
    pub fn dither(&self) -> Option<[[i8; 4]; 4]> {
        // The shifts copy the sign bit of the 4 bits.
        let value = |row, column: u32| (self.bits(row, column * 4, 4) << 4) as i8 >> 4;
        let row = |row| [0, 1, 2, 3].map(|column| value(command::DITHER + row, column));
        self.flag(command::DITHER_ON).then(|| [0, 1, 2, 3].map(row))
    }

    pub fn has_smooth_edges(&self) -> bool {
        self.flag(command::SMOOTH_EDGES_ON)
    }

    /// The GE draws only in the graphics memory.
    fn buffer_address(&self, number: u8) -> PhysAddr {
        PhysAddr(GRAPHICS_MEMORY | self.argument(number) & 0x1F_FFF0)
    }

    fn buffer_stride(&self, number: u8) -> u32 {
        self.bits(number, 0, 11) & !3
    }

    fn test(&self, number: u8) -> Test {
        Test {
            comparison: comparison(self.bits(number, 0, 3)),
            reference: self.bits(number, 8, 8),
            mask: self.bits(number, 16, 8),
        }
    }
}

fn comparison(number: u32) -> Comparison {
    match number {
        0 => Comparison::Never,
        1 => Comparison::Always,
        2 => Comparison::Equal,
        3 => Comparison::NotEqual,
        4 => Comparison::Less,
        5 => Comparison::LessOrEqual,
        6 => Comparison::Greater,
        _ => Comparison::GreaterOrEqual,
    }
}
