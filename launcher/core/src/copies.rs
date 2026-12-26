//! Copies files and folders. The person can see the progress and stop a copy.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

const PART: usize = 1 << 20;
const BLOCK: usize = 1 << 12;

#[derive(Debug)]
pub enum Error {
    Stopped,
    Io(io::Error),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Copies to a new file. `progress` gets the size of each part that is complete.
/// Most of a new Memory Stick is zero, and these blocks use no space in the copy.
pub fn copy_file(
    from: &Path,
    to: &Path,
    mut progress: impl FnMut(u64) -> ControlFlow<()>,
) -> Result<(), Error> {
    let mut source = File::open(from)?;
    let mut copy = OpenOptions::new().write(true).create_new(true).open(to)?;
    let mut part = vec![0; PART];
    let mut size = 0;
    loop {
        let count = read_part(&mut source, &mut part)?;
        write_part(&mut copy, &part[..count])?;
        size += count as u64;
        if progress(count as u64).is_break() {
            return Err(Error::Stopped);
        }
        if count < PART {
            break;
        }
    }
    // The last blocks can be empty.
    copy.set_len(size)?;
    copy.sync_all()?;
    Ok(())
}

/// Gives fewer bytes only at the end of the file.
fn read_part(source: &mut File, part: &mut [u8]) -> io::Result<usize> {
    let mut count = 0;
    while count < part.len() {
        match source.read(&mut part[count..])? {
            0 => break,
            size => count += size,
        }
    }
    Ok(count)
}

fn write_part(copy: &mut File, part: &[u8]) -> io::Result<()> {
    for block in part.chunks(BLOCK) {
        if block.iter().all(|&byte| byte == 0) {
            copy.seek(SeekFrom::Current(block.len() as i64))?;
        } else {
            copy.write_all(block)?;
        }
    }
    Ok(())
}

/// Copies the files with these names to a new folder. The folder gets its name only when the
/// copy is complete. If there is an error, no folder stays.
pub fn copy_folder(
    from: &Path,
    to: &Path,
    names: &[String],
    mut progress: impl FnMut(u64, u64) -> ControlFlow<()>,
) -> Result<(), Error> {
    let mut total = 0;
    for name in names {
        total += fs::metadata(from.join(name))?.len();
    }
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let part = new_part(to, &name)?;
    let mut done = 0;
    let result = names.iter().try_for_each(|name| {
        copy_file(&from.join(name), &part.join(name), |size| {
            done += size;
            progress(done, total)
        })
    });
    match result {
        Ok(()) => fs::rename(part, to)?,
        Err(_) => fs::remove_dir_all(part)?,
    }
    result
}

/// The person selects the location of a backup. A folder that is already there stays.
fn new_part(to: &Path, name: &str) -> io::Result<PathBuf> {
    let mut end = ".new".to_owned();
    loop {
        let part = to.with_file_name(format!(".{name}{end}"));
        match fs::create_dir(&part) {
            Ok(()) => return Ok(part),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => end.push_str(".new"),
            Err(error) => return Err(error),
        }
    }
}
