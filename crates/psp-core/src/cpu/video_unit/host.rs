//! The decoder outside the console. See docs/hardware/video-decoder.md#decoder-of-the-host

use crate::video_decoder::{DecodeError, Picture, SharedDecoder};

#[derive(Default)]
pub struct Host {
    decoder: Option<SharedDecoder>,
    /// Only to use its memory again.
    picture: Picture,
}

impl Host {
    pub fn connect(&mut self, decoder: SharedDecoder) {
        self.decoder = Some(decoder);
    }

    pub fn is_connected(&self) -> bool {
        self.decoder.is_some()
    }

    pub fn decode(&mut self, stream: &[u8]) -> Result<&Picture, DecodeError> {
        let Some(decoder) = &self.decoder else {
            return Err(DecodeError::Unsupported("a picture without a decoder"));
        };
        decoder.borrow_mut().decode(stream, &mut self.picture)?;
        Ok(&self.picture)
    }
}
