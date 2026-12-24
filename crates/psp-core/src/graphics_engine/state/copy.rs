//! The copy of a rectangle in memory.

use super::State;
use crate::address::PhysAddr;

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
        todo!()
    }
}
