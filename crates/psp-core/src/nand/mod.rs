//! The NAND and its controller. See docs/hardware/nand.md.

mod image;

use crate::bus::Bus;
pub use image::{IMAGE_SIZE, NandImage, PAGE_SIZE};

pub fn attach(_image: NandImage, _bus: &mut Bus) {}
