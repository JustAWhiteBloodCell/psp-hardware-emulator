//! A file that keeps data of the console for the next run: a magic value, a version, the
//! data and a hash. See docs/formats/nand-changes.md

use crate::output;
use psp_core::crypto::sha1::sha1;
use std::{error::Error, fs, io::ErrorKind, path::PathBuf};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub const HASH_SIZE: usize = 20;

pub struct Format {
    pub magic: [u8; 8],
    pub version: u32,
    /// The name of the data for an error.
    pub data: &'static str,
}

pub struct KeptFile {
    path: PathBuf,
    format: Format,
}

impl KeptFile {
    /// If the file does not exist, there is no data yet.
    pub fn open<T>(
        file: &str,
        format: Format,
        decode: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<(Self, Option<T>)> {
        let path = PathBuf::from(file);
        let data = match fs::read(&path) {
            Ok(bytes) => format.data(&bytes).and_then(decode).map(Some),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                output::examine_folder(&path).map(|()| None)
            }
            Err(error) => Err(error.into()),
        };
        let data = data.map_err(|error| format!("{file}: {error}"))?;
        Ok((Self { path, format }, data))
    }

    pub fn save(&self, data: &[u8]) -> Result<()> {
        output::replace(&self.path, &self.format.encode(data))
    }
}

impl Format {
    fn encode(&self, data: &[u8]) -> Vec<u8> {
        let mut bytes = [&self.magic, &self.version.to_le_bytes()[..], data].concat();
        let hash = sha1(&bytes);
        bytes.extend(hash);
        bytes
    }

    fn data<'a>(&self, bytes: &'a [u8]) -> Result<&'a [u8]> {
        let mut data = contents(bytes, &self.magic)
            .ok_or_else(|| format!("the file is damaged, or it has no {}", self.data))?;
        if take(&mut data).map(u32::from_le_bytes) == Some(self.version) {
            Ok(data)
        } else {
            Err("the program does not know this version of the format".into())
        }
    }
}

/// Takes the first bytes, if there are sufficient bytes.
pub fn take<const N: usize>(data: &mut &[u8]) -> Option<[u8; N]> {
    let (first, rest) = data.split_first_chunk()?;
    *data = rest;
    Some(*first)
}

/// The bytes between the magic value and the hash, if both are correct.
fn contents<'a>(bytes: &'a [u8], magic: &[u8]) -> Option<&'a [u8]> {
    let (data, hash) = bytes.split_last_chunk::<HASH_SIZE>()?;
    let contents = data.strip_prefix(magic)?;
    (sha1(data) == *hash).then_some(contents)
}
