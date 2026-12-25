//! Saves a series of pictures while the machine runs.

use crate::ppm;
use psp_core::screen::{HEIGHT, WIDTH};
use std::{
    collections::BTreeSet,
    error::Error,
    fmt,
    fs::{self, File},
    io::Write,
    num::NonZeroU64,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// One file for each interval of frames. The first frame has the number 1.
pub struct Series {
    folder: PathBuf,
    interval: NonZeroU64,
    frames: u64,
    /// The files that this run wrote.
    files: BTreeSet<PathBuf>,
    saved: u64,
    /// How many times there was no picture to save.
    missing: u64,
}

impl Series {
    pub fn new(folder: PathBuf, interval: NonZeroU64) -> Self {
        Self {
            folder,
            interval,
            frames: 0,
            files: BTreeSet::new(),
            saved: 0,
            missing: 0,
        }
    }

    /// The run continues after this number of frames.
    #[must_use]
    pub fn after(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }

    /// Continues after this number of frames. New pictures replace the ones of this run.
    pub fn go_to(&mut self, frames: u64) {
        self.frames = frames;
    }

    /// Gets the picture only if this frame is the last one of an interval.
    pub fn end_frame(&mut self, picture: impl FnOnce() -> Result<Option<Vec<u8>>>) -> Result<()> {
        self.frames += 1;
        if !self.frames.is_multiple_of(self.interval.get()) {
            return Ok(());
        }
        let Some(rgb) = picture()? else {
            self.missing += 1;
            return Ok(());
        };
        let file = self.folder.join(format!("frame-{:08}.ppm", self.frames));
        self.save(&file, &rgb)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        self.files.insert(file);
        self.saved += 1;
        Ok(())
    }

    /// A file that a different run wrote is an error.
    fn save(&self, file: &Path, rgb: &[u8]) -> std::io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let mut output = if self.files.contains(file) {
            File::create(file)?
        } else {
            File::create_new(file)?
        };
        output.write_all(&ppm::encode(rgb, WIDTH, HEIGHT))
    }
}

impl fmt::Display for Series {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            frames,
            saved,
            missing,
            ..
        } = self;
        write!(
            text,
            "frames: {frames}, pictures saved: {saved}, pictures missing because the scanout was off: {missing}"
        )
    }
}
