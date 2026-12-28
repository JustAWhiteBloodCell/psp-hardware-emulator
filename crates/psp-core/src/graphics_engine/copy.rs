//! Copies a rectangle in memory. See docs/hardware/graphics-engine.md#copy.

use super::{
    command::Command,
    state::{Copy, CopyArea},
    unsupported,
};
use crate::{address::PhysAddr, fault::Fault, memory::Memory};
use std::ops::Range;

const LARGEST_STRIDE: u32 = 1024;

/// The addresses from the first byte to the last one, for the source and for the destination.
pub fn areas(command: Command, copy: &Copy) -> [Range<u64>; 2] {
    let pixel_size = pixel_size(command);
    [&copy.source, &copy.destination].map(|area| {
        let line = |line| u64::from(line_address(area, line, pixel_size));
        let length = u64::from(copy.width * pixel_size);
        line(0)..line(copy.height.saturating_sub(1)) + length
    })
}

fn pixel_size(command: Command) -> u32 {
    if command.argument() & 1 == 0 { 2 } else { 4 }
}

/// Copies the lines from top to bottom.
pub fn run(command: Command, copy: &Copy, memory: &mut Memory) -> Result<(), Fault> {
    for area in [copy.source, copy.destination] {
        if area.stride > LARGEST_STRIDE {
            return Err(unsupported("the copy stride", area.stride));
        }
    }
    let pixel_size = pixel_size(command);
    let length = copy.width * pixel_size;
    for line in 0..copy.height {
        let source = line_address(&copy.source, line, pixel_size);
        let destination = line_address(&copy.destination, line, pixel_size);
        if (source + 1..source + length).contains(&destination) {
            return Err(unsupported("the overlap of a copied line at", destination));
        }
        let (from, to) = (PhysAddr(source), PhysAddr(destination));
        if memory.mixes_ranges(from, to, length as usize)? {
            return Err(unsupported("the overlap of a copied line at", destination));
        }
        let pixels = memory.read_range(from, length as usize)?.into_owned();
        memory.write_range(to, &pixels)?;
    }
    Ok(())
}

/// The address has 28 bits, and each other number has 11 bits or less. Thus the sum has 32 bits.
fn line_address(area: &CopyArea, line: u32, pixel_size: u32) -> u32 {
    area.address.0 + ((area.y + line) * area.stride + area.x) * pixel_size
}
