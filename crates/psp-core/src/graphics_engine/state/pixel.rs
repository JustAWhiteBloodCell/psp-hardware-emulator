//! The buffers, and the tests and changes for each pixel.

use super::State;
use crate::{address::PhysAddr, screen::PixelFormat};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        todo!()
    }

    pub fn depth_buffer(&self) -> DepthBuffer {
        todo!()
    }

    pub fn clear(&self) -> Option<Clear> {
        todo!()
    }

    pub fn alpha_test(&self) -> Option<Test> {
        todo!()
    }

    pub fn color_test(&self) -> Option<Test> {
        todo!()
    }

    pub fn stencil_test(&self) -> Option<Test> {
        todo!()
    }

    /// The operations after a stencil failure, a depth failure and a pass.
    pub fn stencil_operations(&self) -> [u32; 3] {
        todo!()
    }

    pub fn depth_test(&self) -> Option<Comparison> {
        todo!()
    }

    pub fn writes_depth(&self) -> bool {
        todo!()
    }

    /// The GE does not change the bits that are 1. Alpha is in the highest byte.
    pub fn write_mask(&self) -> u32 {
        todo!()
    }

    pub fn blend(&self) -> Option<Blend> {
        todo!()
    }

    pub fn logic_operation(&self) -> Option<u32> {
        todo!()
    }

    pub fn fog(&self) -> Option<Fog> {
        todo!()
    }

    /// The rows of the matrix. Each value is -8 to 7.
    pub fn dither(&self) -> Option<[[i8; 4]; 4]> {
        todo!()
    }

    pub fn has_smooth_edges(&self) -> bool {
        todo!()
    }
}
