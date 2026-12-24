//! Writes the files that a run makes at its end or a long time after its start.

use std::{
    error::Error,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

/// Replaces the file only after the new one is complete.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut name = path.to_owned().into_os_string();
    name.push(".new");
    let new = PathBuf::from(name);
    write(&new, bytes)
        .and_then(|()| fs::rename(&new, path))
        .map_err(|error| format!("{}: {error}", new.display()).into())
}

fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The run writes the file late, so an absent folder must be an error at the start.
pub fn examine_folder(path: &Path) -> Result<(), Box<dyn Error>> {
    let folder = path.parent().unwrap_or(Path::new(""));
    if folder == Path::new("") || folder.is_dir() {
        Ok(())
    } else {
        Err("the folder does not exist".into())
    }
}
