//! The streams that a new decoder needs to continue a video.
//! See docs/hardware/video-decoder.md#saved-state-of-a-video

use crate::saved_state::{Section, StateError, Value};

const TYPE_BITS: u8 = 0x1F;
const KEY_SLICE: u8 = 5;
/// The parameters of a video and of its pictures.
const PARAMETERS: [u8; 2] = [7, 8];
const START: [u8; 3] = [0, 0, 1];
/// Our own limit. A game on 2.50 needs 137 KiB at most.
pub const MAXIMUM_BYTES: usize = 4 << 20;

#[derive(Default)]
pub struct History {
    /// All different parameters until now. The last ones are valid.
    parameters: Vec<u8>,
    /// The parameters that the last key picture does not have in its own stream.
    older_parameters: Vec<u8>,
    /// The streams of all pictures since the last key picture, and the end of each one.
    bytes: Vec<u8>,
    ends: Vec<u32>,
    is_too_long: bool,
    has_key_picture: bool,
}

impl History {
    pub fn add(&mut self, stream: &[u8]) {
        if parts(stream).any(|part| kind(part) == Some(KEY_SLICE)) {
            self.older_parameters = without(&self.parameters, stream);
            self.is_too_long = false;
            self.has_key_picture = true;
            self.remove_pictures();
        }
        self.add_parameters(stream);
        self.is_too_long |= self.bytes.len() + stream.len() > MAXIMUM_BYTES;
        if self.is_too_long {
            self.remove_pictures();
        } else if self.has_key_picture {
            self.bytes.extend_from_slice(stream);
            self.ends.push(self.bytes.len() as u32);
        }
    }

    /// Without one, a picture can refer to older pictures that nobody has.
    pub fn has_key_picture(&self) -> bool {
        self.has_key_picture
    }

    /// The next key picture ends this.
    pub fn is_too_long(&self) -> bool {
        self.is_too_long
    }

    /// The parameters come before the first picture.
    pub fn older_parameters(&self) -> &[u8] {
        &self.older_parameters
    }

    pub fn pictures(&self) -> impl Iterator<Item = &[u8]> {
        self.ends.iter().scan(0, |start, &end| {
            let picture = self.bytes.get(*start..end as usize);
            *start = end as usize;
            picture
        })
    }

    fn remove_pictures(&mut self) {
        self.bytes.clear();
        self.ends.clear();
    }

    fn add_parameters(&mut self, stream: &[u8]) {
        let is_parameter = |part: &&[u8]| kind(part).is_some_and(|kind| PARAMETERS.contains(&kind));
        for part in parts(stream).filter(is_parameter) {
            let part = [&START, part].concat();
            self.parameters = without(&self.parameters, &part);
            self.parameters.extend(part);
        }
    }
}

/// All parts of `parameters` that are not in `stream`.
fn without(parameters: &[u8], stream: &[u8]) -> Vec<u8> {
    parts(parameters)
        .filter(|part| !parts(stream).any(|other| other == *part))
        .flat_map(|part| [&START, part].concat())
        .collect()
}

fn kind(part: &[u8]) -> Option<u8> {
    part.first().map(|first| first & TYPE_BITS)
}

/// The parts without their start codes and without the zeros after them.
fn parts(stream: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = after_start(stream);
    std::iter::from_fn(move || {
        let part = rest?;
        rest = after_start(part);
        let end = rest.map_or(part.len(), |next| part.len() - next.len() - START.len());
        let zeros = part[..end].iter().rev().take_while(|&&byte| byte == 0);
        Some(&part[..end - zeros.count()])
    })
}

fn after_start(bytes: &[u8]) -> Option<&[u8]> {
    let start = bytes
        .windows(START.len())
        .position(|three| three == START)?;
    bytes.get(start + START.len()..)
}

impl Value for History {
    fn transfer(&mut self, section: &mut Section<'_>) -> Result<(), StateError> {
        let Self {
            parameters,
            older_parameters,
            bytes,
            ends,
            is_too_long,
            has_key_picture,
        } = self;
        section.list(parameters, MAXIMUM_BYTES)?;
        section.list(older_parameters, MAXIMUM_BYTES)?;
        section.list(bytes, MAXIMUM_BYTES)?;
        section.list(ends, MAXIMUM_BYTES)?;
        section.value(is_too_long)?;
        section.value(has_key_picture)?;
        let last = ends.last().map_or(0, |&end| end as usize);
        section.check(
            ends.is_sorted() && last == bytes.len(),
            "the pictures of the video data",
        )
    }
}
