//! One folder with all files of a console. See docs/playing.md#files-of-a-console

use psp_core::memory::BOOT_ROM_SIZE;
use std::{
    error::Error,
    fs::{File, TryLockError},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const BOOT_ROM: &str = "--boot-rom";

/// The window of the last run goes away before its program wrote all files. We selected the time
/// ourselves.
const WAIT_FOR_LOCK: Duration = Duration::from_secs(3);

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct ConsoleFolder {
    files: [String; 3],
    options: Vec<String>,
    _lock: File,
}

impl ConsoleFolder {
    /// No other program can open the folder until this value ends.
    /// `place` is the folder of this repo, which has the boot ROM and the keys. `boot_rom` is the
    /// file of the user in place of our boot ROM.
    pub fn open(place: &Path, folder: &str, boot_rom: Option<&str>) -> Result<Self> {
        let folder = Path::new(folder);
        existing(folder)?;
        let files = [
            match boot_rom {
                Some(file) => complete_boot_rom(Path::new(file))?,
                None => existing(&place.join("bootrom/build/bootrom.bin"))?,
            },
            existing(&folder.join("nand.bin"))?,
            existing(&place.join("firmware/keys.txt"))?,
        ];
        let mut options = vec!["--window".to_owned(), "--add-closed-time".to_owned()];
        let mut add = |option: &str, file: String| options.extend([option.to_owned(), file]);
        for (option, name) in [
            ("--nand-changes", "nand.changes"),
            ("--syscon-state", "syscon"),
            ("--menu-state", "menu.state"),
        ] {
            add(option, text(&folder.join(name))?);
        }
        let [image, changes] = ["stick.img", "stick.changes"].map(|name| folder.join(name));
        // Changes without their image are an error, because the data of the user is in them.
        if image.exists() || changes.exists() {
            add("--memory-stick", existing(&image)?);
            add("--memory-stick-changes", text(&changes)?);
        }
        Ok(Self {
            files,
            options,
            _lock: lock(folder)?,
        })
    }

    /// The boot ROM, the NAND and the keys.
    pub fn files(&self) -> &[String; 3] {
        &self.files
    }

    /// The options of `--boot` for a player.
    pub fn options(&self) -> &[String] {
        &self.options
    }
}

/// Gives the file of `--boot-rom`, and the other options.
pub fn take_boot_rom<'a>(options: &[&'a str]) -> Result<(Option<&'a str>, Vec<&'a str>)> {
    let mut others = options.to_vec();
    let Some(at) = options.iter().position(|option| *option == BOOT_ROM) else {
        return Ok((None, others));
    };
    others.remove(at);
    if at == others.len() || others[at] == BOOT_ROM || others[at + 1..].contains(&BOOT_ROM) {
        return Err(format!("use {BOOT_ROM} one time, with one file").into());
    }
    let file = others.remove(at);
    Ok((Some(file), others))
}

/// A dump has the size of the memory, so a different size shows that it is not complete.
fn complete_boot_rom(file: &Path) -> Result<String> {
    let name = existing(file)?;
    let size = file.metadata()?.len();
    if size == BOOT_ROM_SIZE as u64 {
        Ok(name)
    } else {
        Err(format!("{name} has {size} bytes, and a boot ROM has {BOOT_ROM_SIZE}").into())
    }
}

/// The system removes the lock when the program ends, also after a crash. The file stays.
fn lock(folder: &Path) -> Result<File> {
    let path = folder.join("lock");
    let file = File::create(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    match try_lock_within(&file, WAIT_FOR_LOCK) {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => {
            let folder = folder.display();
            let reason = "If you closed its window, it still saves its files. Try again later";
            Err(format!("{folder} is in use by a different program. {reason}").into())
        }
        // Some file systems have no locks.
        Err(TryLockError::Error(error)) => {
            eprintln!("warning: {}: {error}", path.display());
            Ok(file)
        }
    }
}

/// Tries again until the time ends.
fn try_lock_within(file: &File, time: Duration) -> std::result::Result<(), TryLockError> {
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Err(TryLockError::WouldBlock) if start.elapsed() < time => {
                thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

/// The page tells how to make each file.
fn existing(path: &Path) -> Result<String> {
    if path.exists() {
        text(path)
    } else {
        Err(format!("{} does not exist. See docs/playing.md", path.display()).into())
    }
}

fn text(path: &Path) -> Result<String> {
    let text = path.to_str().map(str::to_owned);
    text.ok_or_else(|| format!("{} is not UTF-8 text", path.display()).into())
}
