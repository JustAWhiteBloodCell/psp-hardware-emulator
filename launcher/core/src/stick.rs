//! The files on a Memory Stick. See docs/launcher.md#memory-sticks
//!
//! Each change is complete or absent, because only a correct result is saved.

use crate::{
    partition::{self, Partition, StickFiles},
    placement::is_usual,
};
use fatfs::{FileSystem, FsOptions};
use std::{
    cell::RefCell,
    fmt,
    fs::{self, OpenOptions},
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    rc::Rc,
};

/// A damaged stick can have a folder that contains itself.
const DEEPEST: usize = 16;
/// `fatfs` has no error kind for this.
const FULL: &str = "No space left on device";

type Dir<'a> = fatfs::Dir<'a, Shared>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_folder: bool,
    pub size: u64,
}

#[derive(Debug)]
pub enum Error {
    Stick(partition::Error),
    Full,
    TooDeep,
    /// This name cannot be a file name on the other side.
    Name(String),
    Io(io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// `fatfs` keeps its disk, but the changes need it after the last write.
#[derive(Clone)]
struct Shared(Rc<RefCell<Partition>>);

/// An empty path is the root of the stick.
pub fn list(stick: &StickFiles, folder: &str) -> Result<Vec<Entry>> {
    let (volume, _) = open(stick)?;
    let mut entries = match open_folder(&volume, folder) {
        Ok(folder) => entries(&folder)?,
        // The PSP makes these folders only when it needs them.
        Err(Error::Io(error)) if error.kind() == ErrorKind::NotFound && is_usual(folder) => {
            Vec::new()
        }
        Err(error) => return Err(error),
    };
    entries.sort_by_key(|entry| (!entry.is_folder, entry.name.to_lowercase()));
    Ok(entries)
}

/// Copies a file or a folder to `target`, which must not exist.
pub fn get(stick: &StickFiles, path: &str, target: &Path) -> Result<()> {
    let (volume, _) = open(stick)?;
    let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
    let parent = open_folder(&volume, parent)?;
    let is_folder = entries(&parent)?
        .iter()
        .any(|entry| entry.is_folder && entry.name.eq_ignore_ascii_case(name));
    if is_folder {
        get_folder(&parent.open_dir(name)?, target, DEEPEST)
    } else {
        get_file(&parent, name, target)
    }
}

/// Copies files and folders into a folder of the stick. An equal name gets the new contents.
pub fn add(stick: &StickFiles, sources: &[PathBuf], folder: &str) -> Result<()> {
    change(stick, |root| {
        let folder = make_folders(root, folder)?;
        for source in sources {
            add_one(&folder, source, DEEPEST)?;
        }
        Ok(())
    })
}

/// Deletes a file, or a folder with all its contents.
pub fn delete(stick: &StickFiles, path: &str) -> Result<()> {
    change(stick, |root| {
        if let Ok(folder) = root.open_dir(path) {
            empty(&folder, DEEPEST)?;
        }
        Ok(root.remove(path)?)
    })
}

fn open(stick: &StickFiles) -> Result<(FileSystem<Shared>, Shared)> {
    let disk = Shared(Rc::new(RefCell::new(stick.open()?)));
    Ok((FileSystem::new(disk.clone(), FsOptions::new())?, disk))
}

fn change(stick: &StickFiles, act: impl FnOnce(&Dir<'_>) -> Result<()>) -> Result<()> {
    let (volume, disk) = open(stick)?;
    act(&volume.root_dir())?;
    volume.unmount()?;
    stick.keep_first_changes()?;
    disk.0.borrow().save()?;
    Ok(())
}

fn open_folder<'a>(volume: &'a FileSystem<Shared>, path: &str) -> Result<Dir<'a>> {
    let root = volume.root_dir();
    if path.is_empty() {
        return Ok(root);
    }
    Ok(root.open_dir(path)?)
}

fn entries(folder: &Dir<'_>) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in folder.iter() {
        let entry = entry?;
        let name = entry.file_name();
        if name != "." && name != ".." {
            entries.push(Entry {
                name,
                is_folder: entry.is_dir(),
                size: entry.len(),
            });
        }
    }
    Ok(entries)
}

fn get_file(folder: &Dir<'_>, name: &str, target: &Path) -> Result<()> {
    let mut source = folder.open_file(name)?;
    let mut copy = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    io::copy(&mut source, &mut copy)?;
    Ok(copy.sync_all()?)
}

fn get_folder(folder: &Dir<'_>, target: &Path, depth: usize) -> Result<()> {
    let depth = depth.checked_sub(1).ok_or(Error::TooDeep)?;
    fs::create_dir(target)?;
    for entry in entries(folder)? {
        // The names come from the stick, so they must stay in the target.
        if entry.name.contains(['/', '\\', '\0']) {
            return Err(Error::Name(entry.name));
        }
        let target = target.join(&entry.name);
        if entry.is_folder {
            get_folder(&folder.open_dir(&entry.name)?, &target, depth)?;
        } else {
            get_file(folder, &entry.name, &target)?;
        }
    }
    Ok(())
}

fn make_folders<'a>(root: &Dir<'a>, path: &str) -> Result<Dir<'a>> {
    let mut folder = root.clone();
    for name in path.split('/').filter(|name| !name.is_empty()) {
        folder = folder.create_dir(name)?;
    }
    Ok(folder)
}

fn add_one(folder: &Dir<'_>, source: &Path, depth: usize) -> Result<()> {
    let depth = depth.checked_sub(1).ok_or(Error::TooDeep)?;
    let name = source.file_name().and_then(|name| name.to_str());
    let name = name.ok_or_else(|| Error::Name(source.display().to_string()))?;
    if !source.is_dir() {
        return add_file(folder, source, name);
    }
    let folder = folder.create_dir(name)?;
    for entry in fs::read_dir(source)? {
        add_one(&folder, &entry?.path(), depth)?;
    }
    Ok(())
}

fn add_file(folder: &Dir<'_>, source: &Path, name: &str) -> Result<()> {
    let mut source = fs::File::open(source)?;
    let mut copy = folder.create_file(name)?;
    copy.truncate()?;
    io::copy(&mut source, &mut copy)?;
    Ok(copy.flush()?)
}

fn empty(folder: &Dir<'_>, depth: usize) -> Result<()> {
    let depth = depth.checked_sub(1).ok_or(Error::TooDeep)?;
    for entry in entries(folder)? {
        if entry.is_folder {
            empty(&folder.open_dir(&entry.name)?, depth)?;
        }
        folder.remove(&entry.name)?;
    }
    Ok(())
}

impl Read for Shared {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.0.borrow_mut().read(bytes)
    }
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.borrow_mut().flush()
    }
}

impl Seek for Shared {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.0.borrow_mut().seek(to)
    }
}

impl From<partition::Error> for Error {
    fn from(error: partition::Error) -> Self {
        Self::Stick(error)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        if error.to_string() == FULL {
            Self::Full
        } else {
            Self::Io(error)
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stick(error) => error.fmt(f),
            Self::Full => write!(f, "The Memory Stick is full. Delete files from it first."),
            Self::TooDeep => write!(f, "There are too many folders in folders."),
            Self::Name(name) => write!(f, "This name is not possible: {name}"),
            Self::Io(error) => write!(f, "The copy failed: {error}"),
        }
    }
}

impl std::error::Error for Error {}
