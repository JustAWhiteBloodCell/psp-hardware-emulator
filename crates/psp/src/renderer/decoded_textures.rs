//! Keeps decoded textures for the host. This is not the texture cache of the GE.
//! See docs/design.md#decoded-textures.

use super::texture::{Contents, Texels};
use std::rc::Rc;

/// The levels of one texture.
pub type Levels = Rc<[Texels]>;

pub struct DecodedTextures {
    /// The last one had the latest use.
    entries: Vec<Entry>,
    /// The bytes of all entries.
    size: usize,
    limit: usize,
    count: u64,
}

struct Entry {
    contents: Vec<Contents<'static>>,
    levels: Levels,
    size: usize,
}

impl DecodedTextures {
    /// The limit is in bytes.
    pub fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            size: 0,
            limit,
            count: 0,
        }
    }

    /// How many textures it decoded.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Decodes the texture only if no entry has the same bytes and settings.
    pub fn get(&mut self, contents: Vec<Contents<'_>>) -> Levels {
        let is_same = |entry: &Entry| are_same(&entry.contents, &contents);
        let entry = match self.entries.iter().rposition(is_same) {
            Some(place) => self.entries.remove(place),
            None => self.decode(contents),
        };
        let levels = entry.levels.clone();
        self.entries.push(entry);
        self.remove_oldest();
        levels
    }

    fn decode(&mut self, contents: Vec<Contents<'_>>) -> Entry {
        let levels: Levels = contents.iter().map(Contents::decode).collect();
        let bytes = contents.iter().map(Contents::size).sum::<usize>();
        let size = bytes + levels.iter().map(|level| level.rgba.len()).sum::<usize>();
        self.count += 1;
        self.size += size;
        Entry {
            contents: contents.into_iter().map(Contents::into_owned).collect(),
            levels,
            size,
        }
    }

    fn remove_oldest(&mut self) {
        let mut number = 0;
        while self.size > self.limit {
            self.size -= self.entries[number].size;
            number += 1;
        }
        self.entries.drain(..number);
    }
}

/// `==` for two lists needs one lifetime.
fn are_same<'a>(first: &[Contents<'a>], second: &[Contents<'a>]) -> bool {
    first == second
}
