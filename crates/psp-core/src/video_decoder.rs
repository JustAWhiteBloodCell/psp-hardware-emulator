//! The interface to the program that decodes the pictures of a video.
//! See docs/hardware/video-decoder.md#decoder-of-the-host

use std::{cell::RefCell, rc::Rc};

/// The machine keeps the decoder when it makes its other parts again.
pub type SharedDecoder = Rc<RefCell<dyn VideoDecoder>>;

pub trait VideoDecoder {
    /// Decodes one picture. `stream` has all its parts with their start codes, as in the memory.
    ///
    /// The Media Engine uses the picture immediately. Thus a decoder that gives a picture later, or
    /// in the order of the display, must get this picture out, or give `DecodeError::Unsupported`.
    /// It must not give a different picture. It keeps the pictures that later ones refer to. If an
    /// older picture is absent, it must give an error, and not a picture.
    fn decode(&mut self, stream: &[u8], picture: &mut Picture) -> Result<(), DecodeError>;

    /// Forgets all pictures. The next one refers to no earlier picture.
    fn reset(&mut self);
}

/// The areas have no space between their lines. The color areas have half the width and half the
/// height. The picture has complete blocks of 16 x 16 pixels, also if the stream hides a part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub brightness: Vec<u8>,
    pub blue: Vec<u8>,
    pub red: Vec<u8>,
}

impl Picture {
    /// Each area has the number of bytes for this size.
    pub fn has_size(&self, width: usize, height: usize) -> bool {
        let color = width / 2 * (height / 2);
        (self.width, self.height) == (width, height)
            && self.brightness.len() == width * height
            && self.blue.len() == color
            && self.red.len() == color
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The stream is not correct. The program of the Media Engine gets an error.
    Data,
    /// The decoder failed, and it has no older pictures now. The Media Engine gets an error, and the
    /// decoder gets its older pictures again before the next one.
    Lost,
    /// The decoder cannot do this, although the stream can be correct. The machine stops.
    Unsupported(&'static str),
}
