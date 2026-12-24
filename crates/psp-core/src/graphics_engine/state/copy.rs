//! The copy of a rectangle in memory.

use super::State;
use crate::{address::PhysAddr, graphics_engine::command};

/// All numbers are in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyArea {
    pub address: PhysAddr,
    pub stride: u32,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copy {
    pub source: CopyArea,
    pub destination: CopyArea,
    pub width: u32,
    pub height: u32,
}

impl State {
    pub fn copy(&self) -> Copy {
        let (width, height) = self.pair(command::COPY_SIZE);
        Copy {
            source: self.copy_area(
                command::COPY_SOURCE,
                command::COPY_SOURCE_STRIDE,
                command::COPY_SOURCE_START,
            ),
            destination: self.copy_area(
                command::COPY_DESTINATION,
                command::COPY_DESTINATION_STRIDE,
                command::COPY_DESTINATION_START,
            ),
            width: width + 1,
            height: height + 1,
        }
    }

    fn copy_area(&self, address: u8, stride: u8, start: u8) -> CopyArea {
        let (x, y) = self.pair(start);
        CopyArea {
            address: self.address(address, stride),
            stride: self.bits(stride, 0, 11) & !7,
            x,
            y,
        }
    }
}
