//! Writes a picture into its 8 buffers. See docs/hardware/video-decoder.md#output

use super::address;
use crate::{
    access::Access,
    address::PhysAddr,
    fault::Fault,
    saved_state::{Section, StateError, Value},
    video_decoder::Picture,
};

/// A column of a buffer has the width of a macroblock.
const LINE: usize = 16;
const COLOR_LINE: usize = LINE / 2;
/// The buffer for the right half of each 32 pixels is 512 KiB after the one for the left half.
const RIGHT_HALF: u32 = 0x8_0000;

/// The registers have one address for two buffers: brightness of the even lines and of the odd
/// lines, then the same for the color.
#[derive(Default)]
pub struct Output {
    addresses: [u32; 4],
}

impl Output {
    pub fn set_address(&mut self, index: u32, value: u32) -> Result<(), Fault> {
        address::check(value, "the address of a picture")?;
        self.addresses[index as usize & 3] = value;
        Ok(())
    }

    pub fn write(
        &self,
        picture: &Picture,
        window: u32,
        bus: &mut impl Access,
    ) -> Result<(), Fault> {
        let bases = self.addresses.map(|value| address::physical(value, window));
        for (y, line) in picture.brightness.chunks_exact(picture.width).enumerate() {
            let size = picture.height / 2 * LINE;
            for (column, bytes) in line.as_chunks::<LINE>().0.iter().enumerate() {
                write_line(place(bases[y & 1], column, size, y), bytes, bus)?;
            }
        }
        let width = picture.width / 2;
        let lines = picture.blue.chunks_exact(width);
        for (y, (blue, red)) in lines.zip(picture.red.chunks_exact(width)).enumerate() {
            let size = picture.height / 4 * LINE;
            let blue = blue.as_chunks::<COLOR_LINE>().0;
            let red = red.as_chunks::<COLOR_LINE>().0;
            for (column, (blue, red)) in blue.iter().zip(red).enumerate() {
                let bytes = std::array::from_fn(|index| [blue, red][index & 1][index / 2]);
                write_line(place(bases[2 + (y & 1)], column, size, y), &bytes, bus)?;
            }
        }
        Ok(())
    }
}

/// `size` is the number of bytes in one column of a buffer.
fn place(base: u32, column: usize, size: usize, y: usize) -> u32 {
    let half = if column & 1 == 0 { 0 } else { RIGHT_HALF };
    base + half + (column / 2 * size + y / 2 * LINE) as u32
}

fn write_line(at: u32, bytes: &[u8; LINE], bus: &mut impl Access) -> Result<(), Fault> {
    for (at, word) in (at..).step_by(4).zip(bytes.as_chunks::<4>().0) {
        bus.write32(PhysAddr(at), u32::from_le_bytes(*word))?;
    }
    Ok(())
}

impl Value for Output {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self { addresses } = self;
        section.value(addresses)
    }
}
