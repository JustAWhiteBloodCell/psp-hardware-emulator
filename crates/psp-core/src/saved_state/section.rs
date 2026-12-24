use super::{StateError, Value};
use std::{borrow::Cow, collections::VecDeque};

/// The bytes of a text.
const TEXT_LIMIT: usize = 256;

enum Data<'a> {
    Save(Vec<u8>),
    /// The bytes that nobody read yet.
    Load(&'a [u8]),
}

/// The state of one part. The same calls save it and load it, in the same sequence.
pub struct Section<'a> {
    name: String,
    data: Data<'a>,
}

impl<'a> Section<'a> {
    pub fn save(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            data: Data::Save(Vec::new()),
        }
    }

    pub fn load(name: &str, bytes: &'a [u8]) -> Self {
        Self {
            name: name.to_owned(),
            data: Data::Load(bytes),
        }
    }

    pub fn value<T: Value>(&mut self, value: &mut T) -> Result<(), StateError> {
        value.transfer(self)
    }

    /// The size is not in the section, so it must always be the same.
    pub fn bytes(&mut self, bytes: &mut [u8]) -> Result<(), StateError> {
        match &mut self.data {
            Data::Save(all) => all.extend_from_slice(bytes),
            Data::Load(rest) => {
                let (first, last) = rest
                    .split_at_checked(bytes.len())
                    .ok_or_else(|| StateError::TooShort(self.name.clone()))?;
                bytes.copy_from_slice(first);
                *rest = last;
            }
        }
        Ok(())
    }

    /// The limit is the largest length that the part can have.
    pub fn list<T: Value + Default>(
        &mut self,
        list: &mut Vec<T>,
        limit: usize,
    ) -> Result<(), StateError> {
        self.list_of(list, limit, T::default)
    }

    /// The function makes a value, and then the section fills it.
    pub fn list_of<T: Value>(
        &mut self,
        list: &mut Vec<T>,
        limit: usize,
        new: impl FnMut() -> T,
    ) -> Result<(), StateError> {
        let mut length = list.len() as u32;
        self.value(&mut length)?;
        self.check(length as usize <= limit, "the length of a list")?;
        self.check_rest(length as usize)?;
        list.resize_with(length as usize, new);
        list.iter_mut().try_for_each(|value| self.value(value))
    }

    /// Each value has a minimum of one byte, so a damaged length cannot reserve much memory.
    fn check_rest(&self, length: usize) -> Result<(), StateError> {
        match &self.data {
            Data::Load(rest) if rest.len() < length => Err(StateError::TooShort(self.name.clone())),
            Data::Load(_) | Data::Save(_) => Ok(()),
        }
    }

    pub fn text(&mut self, text: &mut Cow<'static, str>) -> Result<(), StateError> {
        let mut bytes = text.as_bytes().to_vec();
        self.list(&mut bytes, TEXT_LIMIT)?;
        let loaded = String::from_utf8(bytes);
        self.check(loaded.is_ok(), "a text")?;
        *text = loaded.unwrap_or_default().into();
        Ok(())
    }

    /// The same as `list`.
    pub fn queue<T: Value + Default>(
        &mut self,
        queue: &mut VecDeque<T>,
        limit: usize,
    ) -> Result<(), StateError> {
        let mut list = std::mem::take(queue).into();
        self.list(&mut list, limit)?;
        *queue = list.into();
        Ok(())
    }

    /// Use it for each rule that the program needs, for example the limit of an index.
    pub fn check(&self, is_correct: bool, what: &'static str) -> Result<(), StateError> {
        if is_correct {
            Ok(())
        } else {
            Err(StateError::Invalid {
                section: self.name.clone(),
                what,
            })
        }
    }

    /// The part must read all its bytes.
    pub fn end(self) -> Result<(), StateError> {
        match self.data {
            Data::Save(_) | Data::Load([]) => Ok(()),
            Data::Load(_) => Err(StateError::TooLong(self.name)),
        }
    }

    /// The saved bytes, or the bytes that are not loaded yet.
    pub fn into_bytes(self) -> Vec<u8> {
        match self.data {
            Data::Save(bytes) => bytes,
            Data::Load(rest) => rest.to_vec(),
        }
    }
}
