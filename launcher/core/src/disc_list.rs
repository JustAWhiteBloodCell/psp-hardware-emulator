//! The discs that the person selected. The files stay at their usual place.

use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

/// Each line of the file is one path.
pub struct DiscList(PathBuf);

impl DiscList {
    pub fn new(file: &Path) -> Self {
        Self(file.to_owned())
    }

    pub fn paths(&self) -> io::Result<Vec<PathBuf>> {
        match fs::read_to_string(&self.0) {
            Ok(text) => Ok(text.lines().map(PathBuf::from).collect()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(error),
        }
    }

    pub fn add(&self, disc: &Path) -> io::Result<()> {
        let mut paths = self.paths()?;
        if paths.iter().any(|path| path == disc) {
            return Ok(());
        }
        paths.push(disc.to_owned());
        self.write(&paths)
    }

    /// The file of the disc stays.
    pub fn remove(&self, disc: &Path) -> io::Result<()> {
        let mut paths = self.paths()?;
        paths.retain(|path| path != disc);
        self.write(&paths)
    }

    fn write(&self, paths: &[PathBuf]) -> io::Result<()> {
        let mut text = String::new();
        for path in paths {
            let line = path.to_str().filter(|path| !path.contains('\n'));
            text += line.ok_or(ErrorKind::InvalidFilename)?;
            text.push('\n');
        }
        if let Some(folder) = self.0.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = self.0.with_extension("new");
        fs::write(&new, text)?;
        fs::rename(new, &self.0)
    }
}
