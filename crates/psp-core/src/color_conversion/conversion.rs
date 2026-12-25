use crate::{
    address::PhysAddr,
    color_conversion::picture::{Format, Matrix, Picture, Size},
    fault::Fault,
    memory::Memory,
};

/// The work of one start.
pub struct Conversion {
    pub(super) buffers: [PhysAddr; 8],
    pub(super) size: Size,
    pub(super) matrix: Matrix,
    pub(super) format: Format,
    pub(super) destination: PhysAddr,
}

impl Conversion {
    /// The lines of the RGB picture, with no space between them. `find` gives the memory that
    /// has a buffer at this address.
    pub fn convert<'a>(
        &self,
        find: impl Fn(PhysAddr) -> Result<&'a Memory, Fault>,
    ) -> Result<Vec<u8>, Fault> {
        let picture = Picture::load(find, self.buffers, self.size)?;
        Ok(picture.convert(&self.matrix, self.format.pixel))
    }

    pub fn write(&self, lines: &[u8], memory: &mut Memory) -> Result<(), Fault> {
        let pixel_size = self.format.pixel.size();
        let line_size = self.size.pixels_in_line() * pixel_size;
        let stride = (self.format.stride * pixel_size) as u32;
        let mut address = self.destination;
        for line in lines.chunks_exact(line_size) {
            memory.slice_mut(address, line_size)?.copy_from_slice(line);
            address.0 = address.0.wrapping_add(stride);
        }
        Ok(())
    }
}
