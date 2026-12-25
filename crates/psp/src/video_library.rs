//! Decodes the pictures of a video with a library. See docs/design.md#video-library

use psp_core::video_decoder::{DecodeError, Picture, VideoDecoder};
use rust_h264::{
    decoder::{ChromaFormat, Decoder, Frame},
    error,
    nal::parse_annex_b,
};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A decoder that can fail with a panic. Its `Default` knows no picture.
pub trait Library: Default {
    /// Decodes one picture and gives it immediately.
    fn decode(&mut self, stream: &[u8]) -> Result<Picture, DecodeError>;
}

/// Keeps the emulator safe from a panic of the library.
#[derive(Default)]
pub struct HostDecoder<L = Decoder>(L);

impl<L: Library> VideoDecoder for HostDecoder<L> {
    fn decode(&mut self, stream: &[u8], picture: &mut Picture) -> Result<(), DecodeError> {
        // After a panic, nobody uses the values of the old decoder again.
        let result = catch_unwind(AssertUnwindSafe(|| self.0.decode(stream)));
        *picture = result.unwrap_or_else(|_| {
            self.reset();
            Err(DecodeError::Lost)
        })?;
        Ok(())
    }

    fn reset(&mut self) {
        self.0 = L::default();
    }
}

impl Library for Decoder {
    fn decode(&mut self, stream: &[u8]) -> Result<Picture, DecodeError> {
        for part in parse_annex_b(stream) {
            // The library gives an older picture here if there is a second one in the stream.
            if self
                .decode_nal(&part)
                .map_err(|error| translate(&error))?
                .is_some()
            {
                return Err(DecodeError::Unsupported("two pictures in one stream"));
            }
        }
        // The older pictures stay in the decoder.
        self.flush().ok_or(DecodeError::Data).and_then(picture)
    }
}

fn picture(frame: Frame) -> Result<Picture, DecodeError> {
    if frame.bit_depth != 8 || frame.chroma_format != ChromaFormat::Yuv420 {
        return Err(DecodeError::Unsupported("a different format of the colors"));
    }
    Ok(Picture {
        width: frame.width as usize,
        height: frame.height as usize,
        brightness: frame.y,
        blue: frame.u,
        red: frame.v,
    })
}

fn translate(error: &error::DecodeError) -> DecodeError {
    match error {
        error::DecodeError::UnexpectedEof | error::DecodeError::InvalidSyntax(_) => {
            DecodeError::Data
        }
        error::DecodeError::Unsupported(what) => DecodeError::Unsupported(what),
    }
}
