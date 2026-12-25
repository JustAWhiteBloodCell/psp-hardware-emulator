//! The files that one test needs.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// A path for one test. At the end, it removes the file or the folder, also after a failure.
pub struct Temporary(PathBuf);

impl Temporary {
    /// The files can be large, and `/tmp` is often in the memory of the host.
    pub fn new(name: &str) -> Self {
        let name = format!("{name}-{}", std::process::id());
        Self(Path::new(env!("CARGO_TARGET_TMPDIR")).join(name))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn text(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Temporary {
    /// A panic here would hide the failure of the test. The program does not always write a file.
    fn drop(&mut self) {
        let result = if self.0.is_dir() {
            fs::remove_dir_all(&self.0)
        } else if self.0.exists() {
            fs::remove_file(&self.0)
        } else {
            Ok(())
        };
        if let Err(error) = result {
            eprintln!("{}: {error}", self.0.display());
        }
    }
}
