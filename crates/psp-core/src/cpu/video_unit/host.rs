//! The decoder outside the console. See docs/hardware/video-decoder.md#decoder-of-the-host

use super::history::History;
use crate::{
    saved_state::{Section, StateError, Value},
    video_decoder::{DecodeError, Picture, SharedDecoder},
};

#[derive(Default)]
pub struct Host {
    decoder: Option<SharedDecoder>,
    /// Only to use its memory again.
    picture: Picture,
    history: History,
    /// The decoder has the pictures of the history. This is false in a new unit and after a load.
    is_current: bool,
}

impl Host {
    pub fn connect(&mut self, decoder: SharedDecoder) {
        self.decoder = Some(decoder);
    }

    pub fn is_connected(&self) -> bool {
        self.decoder.is_some()
    }

    /// A saved state cannot continue the video at this time.
    pub fn has_long_history(&self) -> bool {
        self.history.is_too_long()
    }

    pub fn decode(&mut self, stream: &[u8]) -> Result<&Picture, DecodeError> {
        let Some(decoder) = self.decoder.clone() else {
            return Err(DecodeError::Unsupported("a picture without a decoder"));
        };
        self.history.add(stream);
        if self.is_current {
            decoder.borrow_mut().decode(stream, &mut self.picture)?;
        } else {
            self.decode_history(&decoder)?;
        }
        Ok(&self.picture)
    }

    /// The last picture of the history is the new one.
    fn decode_history(&mut self, decoder: &SharedDecoder) -> Result<(), DecodeError> {
        if self.history.is_too_long() {
            return Err(DecodeError::Unsupported("a saved state in a long video"));
        }
        let mut decoder = decoder.borrow_mut();
        decoder.reset();
        self.is_current = true;
        let mut result = Ok(());
        let mut first = self.history.older_parameters().to_vec();
        for stream in self.history.pictures() {
            first.extend_from_slice(stream);
            result = decoder.decode(&first, &mut self.picture);
            // The program already had the error of an older picture.
            if let Err(DecodeError::Unsupported(_)) = result {
                return result;
            }
            first.clear();
        }
        result
    }
}

impl Value for Host {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            decoder: _,
            picture: _,
            history,
            is_current: _,
        } = self;
        section.value(history)
    }
}
