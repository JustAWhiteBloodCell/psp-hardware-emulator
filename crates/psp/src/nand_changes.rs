//! Keeps the changes to the NAND in a file. See docs/formats/nand-changes.md

use psp_core::{
    crypto::sha1::sha1,
    nand::{ChangedPage, PAGE_SIZE},
};
use std::{
    error::Error,
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const MAGIC: [u8; 8] = *b"PSPNANDC";
const VERSION: u32 = 1;
const HASH_SIZE: usize = 20;
type Hash = [u8; HASH_SIZE];

pub struct NandChanges {
    path: PathBuf,
    image: Hash,
    pages: Vec<ChangedPage>,
}

impl NandChanges {
    /// If the file does not exist, there are no changes yet.
    pub fn open(file: &str, image: &str) -> Result<Self> {
        let image = sha1(&fs::read(image).map_err(|error| format!("{image}: {error}"))?);
        let path = PathBuf::from(file);
        let pages = match fs::read(&path) {
            Ok(bytes) => decode(&bytes, &image),
            Err(error) if error.kind() == ErrorKind::NotFound => examine_folder(&path),
            Err(error) => Err(error.into()),
        };
        let pages = pages.map_err(|error| format!("{file}: {error}"))?;
        Ok(Self { path, image, pages })
    }

    /// The changes at the start of the run.
    pub fn pages(&self) -> &[ChangedPage] {
        &self.pages
    }

    /// Replaces the file only after the new one is complete.
    pub fn save(&self, pages: &[ChangedPage]) -> Result<()> {
        let mut name = self.path.clone().into_os_string();
        name.push(".new");
        let new = PathBuf::from(name);
        write(&new, &encode(pages, &self.image))
            .and_then(|()| fs::rename(&new, &self.path))
            .map_err(|error| format!("{}: {error}", new.display()).into())
    }
}

fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The run writes the file at its end, so an absent folder must be an error at the start.
fn examine_folder(path: &Path) -> Result<Vec<ChangedPage>> {
    let folder = path.parent().unwrap_or(Path::new(""));
    if folder == Path::new("") || folder.is_dir() {
        Ok(Vec::new())
    } else {
        Err("the folder does not exist".into())
    }
}

fn encode(pages: &[ChangedPage], image: &Hash) -> Vec<u8> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(image);
    bytes.extend((pages.len() as u32).to_le_bytes());
    for page in pages {
        bytes.extend(page.number().to_le_bytes());
        bytes.extend(page.bytes());
    }
    let hash = sha1(&bytes);
    bytes.extend(hash);
    bytes
}

fn decode(bytes: &[u8], image: &Hash) -> Result<Vec<ChangedPage>> {
    let mut data = contents(bytes).ok_or("the file is damaged, or it has no NAND changes")?;
    let version = take(&mut data).map(u32::from_le_bytes);
    if version != Some(VERSION) {
        return Err("the program does not know this version of the format".into());
    }
    if take(&mut data) != Some(*image) {
        return Err("these changes are for a different NAND image".into());
    }
    pages(data).ok_or("the list of pages is damaged".into())
}

/// The bytes between the magic value and the hash, if both are correct.
fn contents(bytes: &[u8]) -> Option<&[u8]> {
    let (data, hash) = bytes.split_last_chunk::<HASH_SIZE>()?;
    let contents = data.strip_prefix(&MAGIC)?;
    (sha1(data) == *hash).then_some(contents)
}

fn pages(mut data: &[u8]) -> Option<Vec<ChangedPage>> {
    let count = u32::from_le_bytes(take(&mut data)?);
    let pages = (0..count)
        .map(|_| {
            let number = u32::from_le_bytes(take(&mut data)?);
            ChangedPage::new(number, take::<PAGE_SIZE>(&mut data)?)
        })
        .collect::<Option<_>>()?;
    data.is_empty().then_some(pages)
}

fn take<const N: usize>(data: &mut &[u8]) -> Option<[u8; N]> {
    let (first, rest) = data.split_first_chunk()?;
    *data = rest;
    Some(*first)
}
