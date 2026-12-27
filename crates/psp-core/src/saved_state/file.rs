use super::{Section, StateError};
use crate::crypto::sha1::sha1;

/// The first bytes of each saved state.
pub const MAGIC: [u8; 8] = *b"PSPSTATE";
const FORMAT: u32 = 1;
const HASH_SIZE: usize = 20;

/// The name of a part, and the version of its state. Change the version if the state changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionId {
    pub name: &'static str,
    pub version: u32,
}

struct Stored<'a> {
    name: &'a str,
    version: u32,
    data: &'a [u8],
}

enum Data<'a> {
    Save(Vec<u8>),
    /// The sections that nobody read yet.
    Load(Vec<Stored<'a>>),
}

/// The sections of all parts. The same calls save them and load them.
pub struct StateFile<'a> {
    data: Data<'a>,
    /// The names that a part used.
    names: Vec<String>,
    /// The parts that must have a section, because a handle does not save its values.
    owners: Vec<&'static str>,
    /// The start of each name.
    scope: &'static str,
}

impl<'a> StateFile<'a> {
    pub fn save() -> Self {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(FORMAT.to_le_bytes());
        Self::new(Data::Save(bytes))
    }

    pub fn load(bytes: &'a [u8]) -> Result<Self, StateError> {
        let mut rest = contents(bytes).ok_or(StateError::Damaged)?;
        let format = number(&mut rest).ok_or(StateError::Damaged)?;
        if format != FORMAT {
            return Err(StateError::Format(format));
        }
        let mut sections = Vec::<Stored<'_>>::new();
        while !rest.is_empty() {
            let section = stored(&mut rest).ok_or(StateError::Damaged)?;
            if sections.iter().any(|old| old.name == section.name) {
                return Err(StateError::Repeated(section.name.to_owned()));
            }
            sections.push(section);
        }
        Ok(Self::new(Data::Load(sections)))
    }

    fn new(data: Data<'a>) -> Self {
        Self {
            data,
            names: Vec::new(),
            owners: Vec::new(),
            scope: "",
        }
    }

    /// All names in the function start with this text, because two parts can have equal devices.
    pub fn scope(
        &mut self,
        scope: &'static str,
        transfer: impl FnOnce(&mut Self) -> Result<(), StateError>,
    ) -> Result<(), StateError> {
        let old = std::mem::replace(&mut self.scope, scope);
        let result = transfer(self);
        self.scope = old;
        result
    }

    /// Tells if a loaded file has this version of the part. A part can then read its old version.
    pub fn has_version(&self, id: SectionId) -> bool {
        let name = format!("{}{}", self.scope, id.name);
        match &self.data {
            Data::Save(_) => false,
            Data::Load(sections) => sections
                .iter()
                .any(|section| section.name == name && section.version == id.version),
        }
    }

    /// Tells if a loaded file has no section of the part, because the part did not exist.
    pub fn is_without(&self, id: SectionId) -> bool {
        let name = format!("{}{}", self.scope, id.name);
        match &self.data {
            Data::Save(_) => false,
            Data::Load(sections) => sections.iter().all(|section| section.name != name),
        }
    }

    /// Gives the section with this name to the function.
    pub fn section(
        &mut self,
        id: SectionId,
        transfer: impl FnOnce(&mut Section<'_>) -> Result<(), StateError>,
    ) -> Result<(), StateError> {
        let name = format!("{}{}", self.scope, id.name);
        if self.names.contains(&name) {
            return Err(StateError::Repeated(name));
        }
        match &mut self.data {
            Data::Save(bytes) => {
                let mut section = Section::save(&name);
                transfer(&mut section)?;
                write_section(bytes, &name, id.version, &section.into_bytes());
            }
            Data::Load(sections) => {
                let mut section = Section::load(&name, take(sections, &name, id.version)?);
                transfer(&mut section)?;
                section.end()?;
            }
        }
        self.names.push(name);
        Ok(())
    }

    /// For a handle to a part that a different device saves. This is the complete name.
    pub fn saved_by(&mut self, owner: &'static str) {
        self.owners.push(owner);
    }

    /// A machine must read each section, because a section without a reader is lost state.
    pub fn end(self) -> Result<(), StateError> {
        self.check_owners()?;
        match self.data {
            Data::Save(_) => Ok(()),
            Data::Load(sections) => match sections.first() {
                Some(section) => Err(StateError::Unknown(section.name.to_owned())),
                None => Ok(()),
            },
        }
    }

    /// The complete file. A loaded file gives nothing.
    pub fn into_bytes(self) -> Result<Vec<u8>, StateError> {
        let mut bytes = self.bytes_without_hash()?;
        if !bytes.is_empty() {
            let hash = sha1(&bytes);
            bytes.extend(hash);
        }
        Ok(bytes)
    }

    /// All bytes before the hash. The hash is slow, and a comparison of two states does not need
    /// it. But a file always needs it, and `load` refuses these bytes.
    pub fn bytes_without_hash(self) -> Result<Vec<u8>, StateError> {
        self.check_owners()?;
        match self.data {
            Data::Save(bytes) => Ok(bytes),
            Data::Load(_) => Ok(Vec::new()),
        }
    }

    fn check_owners(&self) -> Result<(), StateError> {
        let is_absent = |owner: &&&str| !self.names.iter().any(|name| name == **owner);
        match self.owners.iter().find(is_absent) {
            Some(owner) => Err(StateError::Absent((*owner).to_owned())),
            None => Ok(()),
        }
    }
}

fn write_section(bytes: &mut Vec<u8>, name: &str, version: u32, data: &[u8]) {
    bytes.extend((name.len() as u32).to_le_bytes());
    bytes.extend(name.as_bytes());
    bytes.extend(version.to_le_bytes());
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(data);
}

/// Removes the section, so that a different part cannot read it again.
fn take<'a>(
    sections: &mut Vec<Stored<'a>>,
    name: &str,
    known: u32,
) -> Result<&'a [u8], StateError> {
    let position = sections
        .iter()
        .position(|section| section.name == name)
        .ok_or_else(|| StateError::Absent(name.to_owned()))?;
    let Stored { version, data, .. } = sections.remove(position);
    if version == known {
        Ok(data)
    } else {
        Err(StateError::Version {
            section: name.to_owned(),
            found: version,
            known,
        })
    }
}

/// The bytes between the magic value and the hash, if both are correct.
fn contents(bytes: &[u8]) -> Option<&[u8]> {
    let (data, hash) = bytes.split_last_chunk::<HASH_SIZE>()?;
    let contents = data.strip_prefix(&MAGIC)?;
    (sha1(data) == *hash).then_some(contents)
}

fn stored<'a>(rest: &mut &'a [u8]) -> Option<Stored<'a>> {
    let name = part(rest)?;
    let version = number(rest)?;
    Some(Stored {
        name: str::from_utf8(name).ok()?,
        version,
        data: part(rest)?,
    })
}

/// A length, and then this number of bytes.
fn part<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = number(rest)? as usize;
    let (part, last) = rest.split_at_checked(length)?;
    *rest = last;
    Some(part)
}

fn number(rest: &mut &[u8]) -> Option<u32> {
    let (number, last) = rest.split_first_chunk()?;
    *rest = last;
    Some(u32::from_le_bytes(*number))
}
