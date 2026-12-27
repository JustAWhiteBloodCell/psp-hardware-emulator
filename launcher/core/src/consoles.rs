//! The folder of all consoles. See docs/playing.md#files-of-a-console

use crate::{copies, discs::Version};
use std::{
    fmt,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, ErrorKind},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

const IMAGE: &str = "nand.bin";
const LOCK: &str = "lock";
const STICK: &str = "stick.img";
/// All files of a console. Each program first writes a file with `.new` at its end.
const FILES: [&str; 9] = [
    IMAGE,
    STICK,
    "nand.changes",
    "syscon",
    "stick.changes",
    "stick.changes.first",
    "menu.state",
    FIRMWARE,
    CUSTOM_FIRMWARE,
];
/// tools/start.py writes the version into this file.
const FIRMWARE: &str = "firmware-version";
/// tools/start.py writes `ARK-4` here. Other consoles do not have this file.
const CUSTOM_FIRMWARE: &str = "custom-firmware";
/// The path of the updater, to continue a setup. A complete setup does not have this file.
const UPDATER: &str = "setup-updater";
/// The first version of the app kept this file, so it does not tell if the setup is complete.
const OLD_UPDATER: &str = "updater-path";
/// The path of the folder of ARK-4, also to continue a setup.
const ARK: &str = "ark-path";
const MOST_COPIES: u32 = 9999;
const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Console {
    pub name: String,
    pub state: State,
    /// An old console does not tell it.
    pub firmware: Option<Version>,
    pub custom_firmware: Option<String>,
}

impl Console {
    /// For example `6.61 with ARK-4`.
    pub fn firmware_text(&self) -> Option<String> {
        let version = self.firmware?;
        Some(match &self.custom_firmware {
            Some(custom) => format!("{version} with {custom}"),
            None => version.to_string(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    /// The emulator uses the folder now.
    Running,
    /// The setup did not make the image of the firmware or the Memory Stick.
    Incomplete,
}

/// What goes away with a console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    pub settings: bool,
    pub saved_games: bool,
    pub saved_state: bool,
}

#[derive(Debug)]
pub enum Error {
    /// The name is not safe for a folder.
    Name,
    Exists,
    NoConsole,
    Running,
    /// The backup would be in the console itself.
    Inside,
    /// The folder has something that is not from a console.
    Unknown(String),
    Stopped,
    Io(io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Consoles {
    root: PathBuf,
}

/// The emulator cannot start while this value exists.
struct Locked {
    folder: PathBuf,
    _lock: File,
}

impl Consoles {
    /// `root` has one folder for each console.
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
        }
    }

    pub fn list(&self) -> Result<Vec<Console>> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut consoles = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().into_string().unwrap_or_default();
            if is_safe(&name) && entry.file_type()?.is_dir() {
                let state = state_of(&entry.path())?;
                let fact = |file| fs::read_to_string(entry.path().join(file)).ok();
                consoles.push(Console {
                    name,
                    state,
                    firmware: fact(FIRMWARE).and_then(|text| text.trim().parse().ok()),
                    custom_firmware: fact(CUSTOM_FIRMWARE).map(|text| text.trim().to_owned()),
                });
            }
        }
        consoles.sort_by_key(|console| (console.name.to_lowercase(), console.name.clone()));
        Ok(consoles)
    }

    /// Gives `name`, or `name 2` and so on if there is such a folder.
    pub fn free_name(&self, name: &str) -> String {
        first_free(name, |name| {
            !matches!(self.new_folder(name), Err(Error::Exists))
        })
    }

    /// Does `act` while the emulator cannot start.
    pub fn with_folder<T>(&self, name: &str, act: impl FnOnce(&Path) -> T) -> Result<T> {
        let console = self.lock(name)?;
        Ok(act(&console.folder))
    }

    /// Makes the folder for a setup, or uses the one of a setup that stopped.
    pub fn begin_setup(&self, name: &str, updater: &Path, ark: Option<&Path>) -> Result<()> {
        if !is_safe(name) {
            return Err(Error::Name);
        }
        fs::create_dir_all(self.root.join(name))?;
        let console = self.lock(name)?;
        if !is_incomplete(&console.folder) {
            return Err(Error::Exists);
        }
        write_path(&console.folder.join(UPDATER), updater)?;
        let file = console.folder.join(ARK);
        match ark {
            Some(ark) => Ok(write_path(&file, ark)?),
            None => remove(&file),
        }
    }

    /// Without this, a console without a stick looks like a setup that stopped.
    pub fn complete_setup(&self, name: &str) -> Result<()> {
        self.with_folder(name, forget_setup)?
    }

    /// The updater of a setup that stopped, if the file still exists.
    pub fn updater(&self, name: &str) -> Option<PathBuf> {
        self.path_in(name, UPDATER)
            .or_else(|| self.path_in(name, OLD_UPDATER))
            .filter(|path| path.is_file())
    }

    /// The folder of ARK-4 for a setup that stopped, if it still exists.
    pub fn ark(&self, name: &str) -> Option<PathBuf> {
        self.path_in(name, ARK).filter(|path| path.is_dir())
    }

    fn path_in(&self, name: &str, file: &str) -> Option<PathBuf> {
        let path = fs::read_to_string(self.folder(name).ok()?.join(file)).ok()?;
        Some(path.into())
    }

    pub fn rename(&self, old: &str, new: &str) -> Result<()> {
        let console = self.lock(old)?;
        fs::rename(&console.folder, self.new_folder(new)?)?;
        Ok(())
    }

    /// `progress` gets the bytes that are complete, and the bytes of all files.
    pub fn duplicate(
        &self,
        name: &str,
        new: &str,
        progress: impl FnMut(u64, u64) -> ControlFlow<()>,
    ) -> Result<()> {
        let console = self.lock(name)?;
        self.add_copy(&console.folder, new, progress)
    }

    /// Copies the files to a new folder in a different location.
    pub fn back_up(
        &self,
        name: &str,
        to: &Path,
        progress: impl FnMut(u64, u64) -> ControlFlow<()>,
    ) -> Result<()> {
        let console = self.lock(name)?;
        let parent = to.parent().ok_or(Error::Name)?.canonicalize()?;
        if parent.starts_with(console.folder.canonicalize()?) {
            return Err(Error::Inside);
        }
        if to.exists() {
            return Err(Error::Exists);
        }
        Ok(copies::copy_folder(
            &console.folder,
            to,
            &files_of(&console.folder)?,
            progress,
        )?)
    }

    /// Makes a console from a folder of `back_up`.
    pub fn restore(
        &self,
        backup: &Path,
        name: &str,
        progress: impl FnMut(u64, u64) -> ControlFlow<()>,
    ) -> Result<()> {
        if !backup.join(IMAGE).is_file() {
            return Err(Error::NoConsole);
        }
        self.add_copy(backup, name, progress)
    }

    pub fn loss(&self, name: &str) -> Result<Loss> {
        let folder = self.folder(name)?;
        let has = |file| folder.join(file).exists();
        Ok(Loss {
            settings: has("nand.changes"),
            saved_games: has("stick.changes"),
            saved_state: has("menu.state"),
        })
    }

    /// The person must confirm this first. See `loss`.
    pub fn delete(&self, name: &str) -> Result<()> {
        let console = self.lock(name)?;
        examine_files(&console.folder)?;
        // The list does not show this name, so an interruption leaves no damaged console.
        let old = self.root.join(format!(".{name}.old"));
        remove_rest(&old)?;
        fs::rename(&console.folder, &old)?;
        fs::remove_dir_all(old)?;
        Ok(())
    }

    fn add_copy(
        &self,
        from: &Path,
        name: &str,
        progress: impl FnMut(u64, u64) -> ControlFlow<()>,
    ) -> Result<()> {
        let to = self.new_folder(name)?;
        fs::create_dir_all(&self.root)?;
        remove_rest(&self.root.join(format!(".{name}.new")))?;
        Ok(copies::copy_folder(from, &to, &files_of(from)?, progress)?)
    }

    fn folder(&self, name: &str) -> Result<PathBuf> {
        if !is_safe(name) {
            return Err(Error::Name);
        }
        let folder = self.root.join(name);
        // This does not follow a link.
        match fs::symlink_metadata(&folder) {
            Ok(data) if data.is_dir() => Ok(folder),
            Ok(_) => Err(Error::NoConsole),
            Err(error) if error.kind() == ErrorKind::NotFound => Err(Error::NoConsole),
            Err(error) => Err(error.into()),
        }
    }

    fn new_folder(&self, name: &str) -> Result<PathBuf> {
        match self.folder(name) {
            Err(Error::NoConsole) if !self.root.join(name).is_symlink() => {
                let folder = self.root.join(name);
                if folder.exists() {
                    Err(Error::Exists)
                } else {
                    Ok(folder)
                }
            }
            Ok(_) | Err(Error::NoConsole) => Err(Error::Exists),
            Err(error) => Err(error),
        }
    }

    fn lock(&self, name: &str) -> Result<Locked> {
        let folder = self.folder(name)?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        let file = options.open(folder.join(LOCK))?;
        match file.try_lock() {
            Ok(()) => Ok(Locked {
                folder,
                _lock: file,
            }),
            Err(TryLockError::WouldBlock) => Err(Error::Running),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }
}

/// With a path that is not text, the person selects it again.
fn write_path(file: &Path, path: &Path) -> io::Result<()> {
    fs::write(file, path.to_str().unwrap_or_default())
}

/// Gives `name`, `name 2` and so on. An empty name tells that there are too many.
pub(crate) fn first_free(name: &str, is_free: impl Fn(&String) -> bool) -> String {
    std::iter::once(name.to_owned())
        .chain((2..=MOST_COPIES).map(|number| format!("{name} {number}")))
        .find(is_free)
        .unwrap_or_default()
}

/// Does not make a lock file.
fn state_of(folder: &Path) -> Result<State> {
    let running = match File::open(folder.join(LOCK)) {
        Ok(file) => matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)),
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    Ok(if running {
        State::Running
    } else if is_incomplete(folder) {
        State::Incomplete
    } else {
        State::Idle
    })
}

/// A person can take the stick out of a complete console.
fn is_incomplete(folder: &Path) -> bool {
    let has = |file| folder.join(file).exists();
    !has(IMAGE) || has(UPDATER) && !has(STICK)
}

pub(crate) fn forget_setup(folder: &Path) -> Result<()> {
    remove(&folder.join(ARK))?;
    remove(&folder.join(UPDATER))
}

fn remove(file: &Path) -> Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        Ok(()) | Err(_) => Ok(()),
    }
}

fn files_of(folder: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for name in FILES {
        if folder.join(name).try_exists()? {
            names.push(name.to_owned());
        }
    }
    Ok(names)
}

/// Refuses a folder with a file that is not from a console.
fn examine_files(folder: &Path) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_file() || !is_known(&file) {
            return Err(Error::Unknown(file));
        }
    }
    Ok(())
}

/// Removes the folder of a copy or a deletion that stopped.
fn remove_rest(folder: &Path) -> Result<()> {
    match fs::symlink_metadata(folder) {
        Ok(data) if data.is_dir() => {
            examine_files(folder)?;
            Ok(fs::remove_dir_all(folder)?)
        }
        Ok(_) => Err(Error::Unknown(folder.display().to_string())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn is_known(file: &str) -> bool {
    let file = file.strip_suffix(".new").unwrap_or(file);
    [LOCK, UPDATER, OLD_UPDATER, ARK].contains(&file) || FILES.contains(&file)
}

/// The name is also the name of the folder.
pub(crate) fn is_safe(name: &str) -> bool {
    let refused = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    !name.is_empty()
        && name.chars().count() <= LONGEST_NAME
        && !name.starts_with(['.', ' '])
        && !name.ends_with(['.', ' '])
        && !name.contains(refused)
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<copies::Error> for Error {
    fn from(error: copies::Error) -> Self {
        match error {
            copies::Error::Stopped => Self::Stopped,
            copies::Error::Io(error) => Self::Io(error),
        }
    }
}

/// These texts are for the person. Each one tells the correction, if there is one.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => write!(
                f,
                "This name is not possible. Use 1 to {LONGEST_NAME} characters, and none of \
                 these: / \\ : * ? \" < > |"
            ),
            Self::Exists => write!(f, "This name is in use. Select a different name."),
            Self::NoConsole => write!(f, "There is no console in this folder."),
            Self::Running => write!(f, "The console runs now. Close its window first."),
            Self::Inside => write!(f, "Select a folder that is not in the console itself."),
            Self::Unknown(name) => write!(
                f,
                "The folder also contains \"{name}\", which is not from a console. Move it to a \
                 different folder first."
            ),
            Self::Stopped => write!(f, "You stopped the copy. Nothing changed."),
            Self::Io(error) if error.kind() == ErrorKind::StorageFull => {
                write!(f, "The disk is full. Delete some files, and try again.")
            }
            Self::Io(error) => write!(f, "The computer cannot read or write a file: {error}"),
        }
    }
}

impl std::error::Error for Error {}
