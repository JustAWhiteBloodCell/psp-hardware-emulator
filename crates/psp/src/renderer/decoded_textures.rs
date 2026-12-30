//! Keeps decoded textures for the host. This is not the texture cache of the GE.
//! See docs/design.md#decoded-textures.

use super::texture::Contents;
use std::{mem, rc::Rc, sync::Arc};

/// `T` is a texture with all its levels.
pub struct DecodedTextures<T> {
    /// The last one had the latest use.
    entries: Vec<Entry<T>>,
    /// The bytes of all entries.
    size: usize,
    limit: usize,
    count: u64,
    removed: Vec<Rc<T>>,
}

struct Entry<T> {
    contents: Arc<Vec<Contents<'static>>>,
    texture: Rc<T>,
    size: usize,
}

impl<T> DecodedTextures<T> {
    /// The limit is in bytes.
    pub fn new(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            size: 0,
            limit,
            count: 0,
            removed: Vec::new(),
        }
    }

    /// How many textures it decoded.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Decodes the texture only if no entry has the same bytes and settings. `decode` also gives
    /// the bytes of its result.
    pub fn get<E>(
        &mut self,
        contents: Vec<Contents<'_>>,
        decode: impl FnOnce(&Arc<Vec<Contents<'static>>>) -> Result<(T, usize), E>,
    ) -> Result<Rc<T>, E> {
        let is_same = |entry: &Entry<T>| are_same(&entry.contents, &contents);
        let entry = if let Some(place) = self.entries.iter().rposition(is_same) {
            self.entries.remove(place)
        } else {
            let contents = contents.into_iter().map(Contents::into_owned).collect();
            let contents = Arc::new(contents);
            let (texture, size) = decode(&contents)?;
            self.add(contents, texture, size)
        };
        let texture = entry.texture.clone();
        self.entries.push(entry);
        self.remove_oldest();
        Ok(texture)
    }

    fn add(&mut self, contents: Arc<Vec<Contents<'static>>>, texture: T, size: usize) -> Entry<T> {
        let size = size + contents.iter().map(Contents::size).sum::<usize>();
        self.count += 1;
        self.size += size;
        Entry {
            contents,
            texture: Rc::new(texture),
            size,
        }
    }

    fn remove_oldest(&mut self) {
        let mut number = 0;
        while self.size > self.limit {
            self.size -= self.entries[number].size;
            number += 1;
        }
        let removed = self.entries.drain(..number);
        self.removed.extend(removed.map(|entry| entry.texture));
    }

    /// The textures that lost their place since the last call.
    pub fn take_removed(&mut self) -> Vec<Rc<T>> {
        mem::take(&mut self.removed)
    }
}

/// `==` for two lists needs one lifetime.
fn are_same<'a>(first: &[Contents<'a>], second: &[Contents<'a>]) -> bool {
    first == second
}
