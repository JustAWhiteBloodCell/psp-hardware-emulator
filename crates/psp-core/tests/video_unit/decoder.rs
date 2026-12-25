//! An invented decoder that gives a known picture.

use psp_core::video_decoder::{DecodeError, Picture, VideoDecoder};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Decode(Vec<u8>),
    Reset,
}

/// The test keeps one copy, and the unit gets the other.
#[derive(Clone, Default)]
pub struct Invented {
    pub calls: Rc<RefCell<Vec<Call>>>,
    pub error: Rc<RefCell<Option<DecodeError>>>,
    pub picture: Rc<RefCell<Picture>>,
}

impl VideoDecoder for Invented {
    fn decode(&mut self, stream: &[u8], picture: &mut Picture) -> Result<(), DecodeError> {
        self.calls.borrow_mut().push(Call::Decode(stream.to_vec()));
        picture.clone_from(&self.picture.borrow());
        self.error.borrow().map_or(Ok(()), Err)
    }

    fn reset(&mut self) {
        self.calls.borrow_mut().push(Call::Reset);
    }
}
