//! The ISO files of the person, with their title and the firmware that they need.

use crate::{iso, param_sfo::ParamSfo};
use std::{
    fmt,
    fs::{self, File},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
    str::FromStr,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disc {
    pub title: String,
    pub id: String,
    /// The oldest firmware that starts this disc. Some discs do not tell it.
    pub firmware: Option<Version>,
}

/// The version of a firmware, for example 2.50.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    large: u8,
    small: u8,
}

#[derive(Debug)]
pub enum Error {
    /// The file has no ISO 9660 file system.
    NoDisc,
    Compressed,
    /// The disc has no title of a game.
    NoGame,
    Io(io::Error),
}

impl Disc {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let mut file = File::open(path)?;
        let mut magic = Vec::new();
        file.by_ref().take(4).read_to_end(&mut magic)?;
        if [b"CISO", b"ZISO", b"DAX\0"]
            .iter()
            .any(|&known| magic == known)
        {
            return Err(Error::Compressed);
        }
        file.rewind()?;
        let sfo = iso::read_file(&mut file, &["PSP_GAME", "PARAM.SFO"])?;
        let sfo = sfo.ok_or(Error::NoDisc)?;
        Self::new(&ParamSfo::new(&sfo).ok_or(Error::NoGame)?)
    }

    fn new(sfo: &ParamSfo<'_>) -> Result<Self, Error> {
        let version = sfo.text("PSP_SYSTEM_VER");
        Ok(Self {
            title: sfo.text("TITLE").ok_or(Error::NoGame)?,
            id: sfo.text("DISC_ID").unwrap_or_default(),
            firmware: version.and_then(|version| version.parse().ok()),
        })
    }

    pub fn starts_with(&self, firmware: Version) -> bool {
        self.firmware.is_none_or(|oldest| firmware >= oldest)
    }
}

/// Gives the ISO files of a folder, in the sequence of their names.
pub fn scan(folder: &Path) -> io::Result<Vec<(PathBuf, Result<Disc, Error>)>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let extension = path.extension().unwrap_or_default();
        if extension.eq_ignore_ascii_case("iso") {
            paths.push(path);
        }
    }
    paths.sort_by_key(|path| path.to_string_lossy().to_lowercase());
    let discs = paths.into_iter().map(|path| {
        let disc = Disc::open(&path);
        (path, disc)
    });
    Ok(discs.collect())
}

impl FromStr for Version {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (large, small) = text.split_once('.').ok_or(())?;
        let are_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if small.len() != 2 || !are_digits(large) || !are_digits(small) {
            return Err(());
        }
        Ok(Self {
            large: large.parse().map_err(|_| ())?,
            small: small.parse().map_err(|_| ())?,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:02}", self.large, self.small)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDisc => write!(f, "This file is not the image of a PSP disc."),
            Self::Compressed => write!(
                f,
                "This file is compressed. Change it to an ISO file with the program that made it."
            ),
            Self::NoGame => write!(f, "This disc has no program for the PSP."),
            Self::Io(error) => write!(f, "The computer cannot read the file: {error}"),
        }
    }
}

impl std::error::Error for Error {}
