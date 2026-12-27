//! All Memory Sticks: the ones in consoles, and the free ones. See docs/launcher.md#memory-sticks

use crate::{
    consoles::{self, Consoles},
    copies,
    partition::StickFiles,
};
use std::{
    fmt, fs,
    io::{self, ErrorKind},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

/// The ends of the names of the files of a stick. The image must be the first one.
const PARTS: [&str; 3] = ["img", "changes", "changes.first"];
/// The state of "Save" in the menu bar of the emulator.
const SAVED_STATE: &str = "menu.state";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Home {
    /// The stick is in this console.
    Console(String),
    /// The stick is free, and this is its own name.
    Free(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stick {
    pub home: Home,
    /// The size of the image in bytes.
    pub size: u64,
}

#[derive(Debug)]
pub enum Error {
    Console(consoles::Error),
    /// The console has a stick already.
    HasStick,
    NoStick,
    Io(io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Sticks {
    consoles: PathBuf,
    folder: PathBuf,
}

impl Sticks {
    /// `folder` has the free sticks.
    pub fn new(consoles: &Path, folder: &Path) -> Self {
        Self {
            consoles: consoles.to_owned(),
            folder: folder.to_owned(),
        }
    }

    pub fn list(&self) -> Result<Vec<Stick>> {
        let mut sticks = Vec::new();
        for console in self.store().list()? {
            let home = Home::Console(console.name);
            let size = size_of(&self.files(&home)[0])?;
            sticks.extend(size.map(|size| Stick { home, size }));
        }
        for name in self.free_names(".img")? {
            let home = Home::Free(name);
            let size = size_of(&self.files(&home)[0])?;
            sticks.extend(size.map(|size| Stick { home, size }));
        }
        Ok(sticks)
    }

    /// Gives saved data without its image, for example after the computer stopped during a move.
    pub fn without_image(&self) -> Result<Vec<PathBuf>> {
        let consoles = self.store().list()?.into_iter();
        let mut homes: Vec<_> = consoles
            .map(|console| Home::Console(console.name))
            .collect();
        homes.extend(self.free_names(".changes")?.into_iter().map(Home::Free));
        let parts = homes.iter().map(|home| self.files(home));
        let lost = parts.filter(|[image, changes, _]| changes.exists() && !image.exists());
        Ok(lost.map(|[_, changes, _]| changes).collect())
    }

    /// The emulator refuses this state after a change of the stick.
    pub fn has_saved_state(&self, home: &Home) -> bool {
        match home {
            Home::Console(name) => self.consoles.join(name).join(SAVED_STATE).exists(),
            Home::Free(_) => false,
        }
    }

    /// Does `act` while the emulator cannot use the stick.
    pub fn with_stick<T>(&self, home: &Home, act: impl FnOnce(&StickFiles) -> T) -> Result<T> {
        let [image, changes, _] = self.files(home);
        self.locked(home, || {
            if image.is_file() {
                Ok(act(&StickFiles::new(&image, &changes)))
            } else {
                Err(Error::NoStick)
            }
        })
    }

    /// Takes the stick out of the console. It becomes free, with the name that this gives.
    pub fn take_out(&self, console: &str) -> Result<String> {
        let home = Home::Console(console.to_owned());
        self.locked(&home, || {
            fs::create_dir_all(&self.folder)?;
            let name = self.free_name(console);
            let from = self.files(&home);
            if from[0].is_file() {
                // The setup made this stick, so it was complete.
                consoles::forget_setup(&self.consoles.join(console))?;
            }
            move_files(&from, &self.files(&Home::Free(name.clone())))?;
            Ok(name)
        })
    }

    pub fn give(&self, stick: &str, console: &str) -> Result<()> {
        let home = Home::Console(console.to_owned());
        self.locked(&home, || {
            let to = self.files(&home);
            // Old changes without an image would damage the new stick.
            if to.iter().any(|file| file.exists()) {
                return Err(Error::HasStick);
            }
            move_files(&self.files(&Home::Free(stick.to_owned())), &to)
        })
    }

    /// Only a free stick has its own name.
    pub fn rename(&self, old: &str, new: &str) -> Result<()> {
        if !consoles::is_safe(new) {
            return Err(consoles::Error::Name.into());
        }
        let to = self.files(&Home::Free(new.to_owned()));
        if to.iter().any(|file| file.exists()) {
            return Err(consoles::Error::Exists.into());
        }
        move_files(&self.files(&Home::Free(old.to_owned())), &to)
    }

    /// Makes a free copy of the stick with its present files.
    pub fn duplicate(&self, home: &Home) -> Result<String> {
        self.locked(home, || {
            fs::create_dir_all(&self.folder)?;
            let (Home::Console(name) | Home::Free(name)) = home;
            let new = self.free_name(name);
            let (from, to) = (self.files(home), self.files(&Home::Free(new.clone())));
            // The list shows the copy only with its image, so the image is the last file.
            for (from, to) in from.iter().zip(&to).rev() {
                if from.exists() {
                    copy(from, to)?;
                }
            }
            Ok(new)
        })
    }

    /// The person must confirm this first.
    pub fn delete(&self, stick: &str) -> Result<()> {
        for file in self.files(&Home::Free(stick.to_owned())) {
            if file.exists() {
                fs::remove_file(file)?;
            }
        }
        Ok(())
    }

    /// The image for a new free stick, and its name.
    pub fn new_image(&self, name: &str) -> Result<(PathBuf, String)> {
        fs::create_dir_all(&self.folder)?;
        let name = self.free_name(name);
        let [image, ..] = self.files(&Home::Free(name.clone()));
        Ok((image, name))
    }

    fn store(&self) -> Consoles {
        Consoles::new(&self.consoles)
    }

    fn locked<T>(&self, home: &Home, act: impl FnOnce() -> Result<T>) -> Result<T> {
        match home {
            Home::Console(name) => self.store().with_folder(name, |_| act())?,
            Home::Free(_) => act(),
        }
    }

    fn files(&self, home: &Home) -> [PathBuf; 3] {
        let start = match home {
            Home::Console(name) => self.consoles.join(name).join("stick"),
            Home::Free(name) => self.folder.join(name),
        };
        PARTS.map(|part| {
            let mut file = start.clone().into_os_string();
            file.push(".");
            file.push(part);
            PathBuf::from(file)
        })
    }

    fn free_names(&self, end: &str) -> Result<Vec<String>> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut names = Vec::new();
        for entry in entries {
            let file = entry?.file_name().into_string().unwrap_or_default();
            names.extend(file.strip_suffix(end).map(str::to_owned));
        }
        names.sort_by_key(|name| name.to_lowercase());
        Ok(names)
    }

    fn free_name(&self, name: &str) -> String {
        let is_free = |name: &String| {
            let files = self.files(&Home::Free(name.clone()));
            files.iter().all(|file| !file.exists())
        };
        consoles::first_free(name, is_free)
    }
}

fn size_of(image: &Path) -> io::Result<Option<u64>> {
    match fs::metadata(image) {
        Ok(data) => Ok(data.is_file().then_some(data.len())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// After an error, all files are at their old place again.
fn move_files(from: &[PathBuf; 3], to: &[PathBuf; 3]) -> Result<()> {
    if !from[0].is_file() {
        return Err(Error::NoStick);
    }
    let mut complete = Vec::new();
    for (from, to) in from.iter().zip(to).filter(|(from, _)| from.exists()) {
        if let Err(error) = fs::rename(from, to) {
            for (from, to) in complete {
                fs::rename(to, from)?;
            }
            return Err(error.into());
        }
        complete.push((from, to));
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    let mut new = to.to_owned().into_os_string();
    new.push(".new");
    let new = PathBuf::from(new);
    if new.exists() {
        fs::remove_file(&new)?;
    }
    let result = copies::copy_file(from, &new, |_| ControlFlow::Continue(()));
    result.map_err(consoles::Error::from)?;
    Ok(fs::rename(new, to)?)
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<consoles::Error> for Error {
    fn from(error: consoles::Error) -> Self {
        Self::Console(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Console(error) => error.fmt(f),
            Self::HasStick => write!(f, "This console has a Memory Stick. Take it out first."),
            Self::NoStick => write!(f, "The Memory Stick is not there."),
            Self::Io(error) => write!(f, "The computer cannot read or write a file: {error}"),
        }
    }
}

impl std::error::Error for Error {}
